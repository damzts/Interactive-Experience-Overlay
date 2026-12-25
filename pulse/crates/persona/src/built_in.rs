//! What the personas say about events when the host wrote no lines of their own for them.

use crate::phrasebook::Event;
use pulse_settings::Language::{self, English, Spanish};

/// Every event in every language. Nobody's gender is known, so no line assumes one.
pub const BUILT_IN: [(Event, Language, [&str; 3]); 16] = [
    (
        Event::Sub,
        English,
        [
            "Welcome aboard, {name}!",
            "A new subscriber! Hi, {name}, make yourself at home!",
            "Thank you for the sub, {name}!",
        ],
    ),
    (
        Event::Sub,
        Spanish,
        [
            "¡Qué alegría tenerte a bordo, {name}!",
            "¡Tenemos sub nuevo! Hola, {name}, estás en tu casa.",
            "¡Gracias por el sub, {name}!",
        ],
    ),
    (
        Event::Resub,
        English,
        [
            "{months} months with us! Thank you, {name}!",
            "Welcome back, {name}! That makes {months} months.",
            "Still here after {months} months, {name}? I like you.",
        ],
    ),
    (
        Event::Resub,
        Spanish,
        [
            "¡{months} meses con nosotros! ¡Gracias, {name}!",
            "¡{name} sigue por aquí! Ya van {months} meses.",
            "¿{months} meses y no te aburres, {name}? Me caes bien.",
        ],
    ),
    (
        Event::Gift,
        English,
        [
            "Look, {name} gave {to} a sub! How kind!",
            "Aww, {name} got {to} a sub. That was sweet.",
            "One gift sub from {name}, for {to}! Thank you!",
        ],
    ),
    (
        Event::Gift,
        Spanish,
        [
            "¡Miren, {name} le regaló un sub a {to}! ¡Qué lindo!",
            "Ay, {name} le regaló un sub a {to}. Qué detalle.",
            "¡Un sub de parte de {name} para {to}! ¡Gracias!",
        ],
    ),
    (
        Event::Gifts,
        English,
        [
            "Whoa! That's {count} gift subs from {name}! Thank you!",
            "Hold on, {name} just gave away {count} subs? All at once?",
            "It's raining subs! {count} of them, all from {name}!",
        ],
    ),
    (
        Event::Gifts,
        Spanish,
        [
            "¡Guau! ¡{name} acaba de regalar {count} subs! ¡Gracias!",
            "A ver, ¿{name} regaló {count} subs? ¿Todos de una vez?",
            "¡Están lloviendo subs! ¡Son {count}, y todos de {name}!",
        ],
    ),
    (
        Event::Raid,
        English,
        [
            "A raid! It's {name}, with a party of {count}! Welcome in!",
            "Raid alert! Everyone say hi to {name} and a crew of {count}!",
            "Oh! Visitors! Welcome, {name}, and your party of {count}!",
        ],
    ),
    (
        Event::Raid,
        Spanish,
        [
            "¡Una raid! ¡Es {name}, con un grupo de {count}! ¡Pasen, pasen!",
            "¡Alerta de raid! ¡Saluden todos a {name} y a su grupo de {count}!",
            "¡Uy, visitas! ¡Hola, {name}, y hola a tu grupo de {count}!",
        ],
    ),
    (
        Event::Follow,
        English,
        [
            "Oh, a new face! Hi, {name}, thanks for the follow!",
            "{name} is following us now. Nice to meet you!",
            "Thank you for the follow, {name}!",
        ],
    ),
    (
        Event::Follow,
        Spanish,
        [
            "¡Oh, una cara nueva! ¡Hola, {name}, gracias por el follow!",
            "{name} ya nos sigue. ¡Mucho gusto!",
            "¡Gracias por seguirnos, {name}!",
        ],
    ),
    (
        Event::Follows,
        English,
        [
            "Whoa, {count} new followers at once! Hi, everyone!",
            "{count} of you just followed? Welcome, all of you!",
            "Hold on, where did {count} new followers come from? Hi!",
        ],
    ),
    (
        Event::Follows,
        Spanish,
        [
            "¡Guau, {count} seguidores nuevos de golpe! ¡Hola a todos!",
            "¿{count} de ustedes nos acaban de seguir? ¡Qué gusto tenerlos aquí!",
            "Un momento, ¿de dónde salieron {count} seguidores nuevos? ¡Hola!",
        ],
    ),
    (
        Event::Also,
        English,
        ["And thank you too, {names}!", "Thanks to {names} as well!", "Lots of love for {names} too!"],
    ),
    (
        Event::Also,
        Spanish,
        ["¡Y gracias también a {names}!", "¡Un aplauso también para {names}!", "¡Y mucho cariño para {names}!"],
    ),
];
