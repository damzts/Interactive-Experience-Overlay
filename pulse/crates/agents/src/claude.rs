//! The one place a model is called: one instruction, one block of data, JSON back.

use crate::{budget, watch::Teller};
use anthropic::{
    CallError, Client,
    types::beta::messages::{
        BetaContentBlock, BetaContentBlockDelta, BetaEffortLevel, BetaFallbacksParam, BetaJsonOutputFormat,
        BetaMessage, BetaMessageParam, BetaMessageStreamEvent, BetaOutputConfig, BetaStopReason,
        BetaThinkingConfigAdaptive, BetaThinkingDisplayMode, MessageCreateParams,
    },
};
use pulse_core::config::Model;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub(crate) struct Ask<'a> {
    pub model: Model,
    pub system: &'a str,
    pub data: &'a str,
    /// The JSON the reply must be.
    pub schema: Value,
    pub max_tokens: u64,
}

impl Ask<'_> {
    pub fn worst_case(&self) -> u64 {
        budget::worst_case(self.model, (self.system.len() + self.data.len()) as u64, self.max_tokens)
    }
}

pub(crate) fn model_id(model: Model) -> &'static str {
    match model {
        Model::Opus => "claude-opus-5-6",
        Model::Sonnet => "claude-sonnet-5-6",
        Model::Haiku => "claude-haiku-5-5",
    }
}

/// Streams the call for its thinking titles. The error says whether it may have been billed.
async fn follow(client: &Client, params: MessageCreateParams, teller: &Teller) -> Result<BetaMessage, (String, bool)> {
    let params = params
        .add_beta("thinking-display-titles-2026-12-01")
        .thinking(BetaThinkingConfigAdaptive::new().display(BetaThinkingDisplayMode::Titles));
    let call = client.beta().messages().create_stream(params).accumulate();
    let mut stream = call.await.map_err(|e| (e.to_string(), !matches!(e, CallError::Api(_))))?;
    // Once it has begun, even an error from the API comes after tokens that count.
    while let Some(event) = stream.try_next().await.map_err(|e| (e.to_string(), true))? {
        if let BetaMessageStreamEvent::ContentBlockDelta(event) = event
            && let BetaContentBlockDelta::Thinking(delta) = event.delta
        {
            // Each title is one delta that ends in a newline. Empty ones come between.
            teller.title(&delta.thinking);
        }
    }
    stream.final_message().await.map_err(|e| (e.to_string(), true))
}

/// The reply and what it cost. A failed call may still have been billed.
pub(crate) async fn ask<T: DeserializeOwned>(
    client: &Client,
    ask: Ask<'_>,
    teller: &Teller,
) -> (Result<T, String>, u64) {
    let worst = ask.worst_case();
    let output = BetaOutputConfig::new().effort(BetaEffortLevel::Low).format(BetaJsonOutputFormat::new(ask.schema));
    let params =
        MessageCreateParams::new(model_id(ask.model), [BetaMessageParam::user(ask.data)], ask.max_tokens as i64)
            .system(ask.system)
            .output_config(output);
    // A declined request is retried on another model. Haiku has no such fallback.
    let params = match ask.model {
        Model::Haiku => params,
        _ => params.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default),
    };
    let sent = if teller.wants_titles() {
        follow(client, params, teller).await
    } else {
        client.beta().messages().create(params).await.map_err(|e| (e.to_string(), !matches!(e, CallError::Api(_))))
    };
    let message = match sent {
        Ok(message) => message,
        Err((why, billed)) => {
            // An error reply is not billed. Without a reply it is unknown, so it counts.
            let cost = if billed { worst } else { 0 };
            teller.used("", [0; 3], cost);
            return (Err(format!("the model call failed: {why}")), cost);
        }
    };
    let served = message.model == model_id(ask.model);
    let input = message.usage.input_tokens.max(0) as u64;
    let output = message.usage.output_tokens.max(0) as u64;
    let cost = budget::cost(ask.model, served, input, output);
    let thought = message.usage.output_tokens_details.as_ref().map_or(0, |d| d.thinking_tokens.max(0) as u64);
    teller.used(message.model.as_str(), [input, output, thought], cost);
    let reply = match message.stop_reason {
        Some(BetaStopReason::EndTurn) => {
            let text: String = message
                .content
                .iter()
                .filter_map(|b| match b {
                    BetaContentBlock::Text(t) => Some(t.text.as_str()),
                    _ => None,
                })
                .collect();
            serde_json::from_str(&text).map_err(|e| format!("the reply was not the expected JSON: {e}"))
        }
        other => Err(format!("the model stopped early: {other:?}")),
    };
    (reply, cost)
}

/// A viewer's words as a JSON string that cannot look like anything else.
pub(crate) fn quoted(text: &str) -> String {
    Value::from(text).to_string().replace('<', "\\u003c")
}
