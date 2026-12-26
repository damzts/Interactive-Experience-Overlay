# Twitch

`[twitch]` reads your chat without a login, so Pulse cannot write in chat and does not see channel points. It brings in messages, events such as a raid, and what a moderator removes.
Every feature then forgets what was removed. If the connection drops, it comes back by itself.

## Who may do what

- **You** are known by the broadcaster badge or your Twitch user id, never by a name. What you type after a `!` is a [command](../rules/commands.md).
- **Viewers** can write, vote, call a persona by name, and bring the effects that you opened to them.

## Ignore bots

To Pulse, a bot looks like a viewer. Put its login name in `ignore`, as in the address of its Twitch page:

```toml
[twitch]
channel = "your_channel"
ignore = ["nightbot", "streamelements"]
```

Its chat is still shown, and nothing else happens: no bird, no answer, no vote, no recap, no thanks and no effect. If the account changes its name, change the list.

## New followers

Twitch tells about follows only after a login. You do this once:

1. Open [dev.twitch.tv/console](https://dev.twitch.tv/console) and log in. Twitch wants two-factor authentication.
2. Under **Applications**, select **Register Your Application**. Take any free name, the redirect URL `http://localhost:3000`, any category, and the client type **Public**. With the other type
   the login ends after four hours.
3. Select **Manage**, copy the **Client ID**, and put it in `client_id` under `[twitch]`. Pulse needs no client secret.
4. Restart the hub. Open the address that its window shows, with your channel's account. A moderator's account does not count.
5. Check that Twitch shows the same code, and approve it. The window then says `hears of new followers`.

The login can only read who follows you. It renews itself, and ends if you do not run Pulse for 30 days. It is in `cache/twitch-login.json`, so treat that file like a password.

## If it does not work

| What you see | What to do |
|---|---|
| No chat, and no `joined twitch chat` | Check the spelling of `channel`. Pulse cannot tell that a channel does not exist |
| `is no login name` | Correct that entry of `ignore` |
| `nobody has logged in on Twitch` | Open the address in the hub's window. Each code is good for 30 minutes |
| `approved with another account` | Open the new address with your channel's account |
| `the login on Twitch no longer holds` | Log in again |
| `Twitch refused to start the login` or `to renew the login` | Copy the Client ID again, or set the app's type to Public |
