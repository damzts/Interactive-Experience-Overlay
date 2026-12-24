# Thanking people

`[events]` makes your personas react to subs, resubs, gift subs, raids and new followers. Everything that comes in while one
of them waits to speak goes in one line, with the biggest news first. A follow is the smallest.

A follower is thanked once, even if they follow again, until you restart the hub. More than five new followers in a second are
a crowd, as follow bots bring. The line then says how many there were, without names.

## What runs it

`thanks` hears what happens on Twitch and when a line has ended. It offers a line that goes before everything else, and one
at a time.

## What it needs

[A persona](persona.md), [`[twitch]`](twitch.md), and `phrasebook.toml`, which comes with Pulse. New followers also need a
login on Twitch, as the next part says. Without it, everything else on this page works.

## Set up new followers

You do this once. Pulse never sees your password, and the login only lets it read who follows you.

1. Open [dev.twitch.tv/console](https://dev.twitch.tv/console) and log in. Twitch asks you to turn on two-factor
   authentication, if it is off.
2. Under **Applications**, select **Register Your Application**:
   - **Name:** any name that nobody else has taken.
   - **OAuth Redirect URLs:** `http://localhost:3000`. Pulse does not use it, but Twitch wants one.
   - **Category:** the one that fits best.
   - **Client Type:** Public. With the other type, the login ends after four hours.
3. Select **Manage** next to your new app, and copy its **Client ID**. Pulse needs no client secret.
4. Put the Client ID in `pulse.toml`:

   ```toml
   [twitch]
   channel = "your_channel"
   client_id = "..."
   ```

5. Restart the hub. Its window shows an address and a code.
6. Open the address in a browser that is logged in with your channel's account.
7. Check that Twitch shows the same code, and approve it. The hub's window then says `hears of new followers`.

The login renews itself and survives a restart. If you do not run Pulse for 30 days, it ends, and the window shows a new address.

`cache/twitch-login.json` holds the login. Treat it like a password. To end the login, disconnect the app under **Connections**
in your Twitch settings, and empty `client_id`.

## Settings

| Setting | Default | Does |
|---|---|---|
| `who` | `main` | Who says thanks, for each kind of event that does not set its own, like `["ene", "shintaro"]`. Several take turns, see [who does what](persona.md#who-does-what) |
| `phrasebook` | `"phrasebook.toml"` | The file with your own lines, next to `pulse.toml` |

### Each kind by itself

Every kind of event can have a table of its own. What you leave out stays as it is:

```toml
[events.follow]
on = false

[events.raid]
who = ["shintaro"]
least = 5
```

The kinds are `follow`, `sub`, `resub`, `gift`, `gifts` and `raid`. `gifts` is several gift subs at once, and a crowd of new
followers belongs to `follow`.

| Setting | Default | Does |
|---|---|---|
| `on` | `true` | With `false` nobody says anything about it |
| `who` | the `who` of `[events]` | Who says thanks for this kind |
| `least` | none | Anything smaller is passed over: viewers for `raid`, subs for `gifts`, months for `resub`. The other kinds have no size |

When several things happen at once, whoever does the biggest news says the line. What is off or too small is not in it.

### Your own lines

There are built-in lines in English and Spanish for everything, so you need none. A persona uses those in its
[`languages`](persona.md#settings), or English without any. To write your own, add a `[[line]]` with an `event` to `phrasebook.toml`:

```toml
[[line]]
event = "raid"
text = "¡Una raid! ¡Es {name}, con {count} personas!"
language = "Spanish"
who = ["shintaro"]
```

Only `event` and `text` are needed. [The page of `[idle]`](idle.md#settings) explains the rest, which is the same for every line.

| `event` | For | Is filled in |
|---|---|---|
| `sub` | a new sub | `{name}` |
| `resub` | a sub that goes on | `{name}`, `{months}` |
| `gift` | one gift sub | `{name}`, `{to}` |
| `gifts` | several gift subs at once | `{name}`, `{count}` |
| `raid` | a raid | `{name}`, `{count}` |
| `follow` | a new follower | `{name}` |
| `follows` | a crowd of new followers | `{count}` |
| `also` | what is added when several things happen at once | `{names}` |

Your line replaces the built-in ones for its event, but only in its `language` and for those in its `who`. So with the line above,
Shintaro says only that about a raid in Spanish, and everybody else keeps the built-in lines.

A giver who stays anonymous is "someone" or "alguien". A name with something from `deny` is not thanked.

## If it does not work

If the hub says that `the table [events] is gone from this file`, your phrasebook is from an older Pulse. The message has the lines
to put in its place.

For new followers, `http://127.0.0.1:7777/healthz` says after `no follows:` what is wrong, and so does the hub's window.

| What you see | What to do |
|---|---|
| `nobody has logged in on Twitch` | Open the address in the hub's window. Each code is good for 30 minutes, and then a new one is shown |
| `approved with another account` | Open the new address with your channel's account. A moderator's account does not count |
| `the login on Twitch no longer holds` | You disconnected the app, changed your password, or the hub was stopped during a renewal. Log in again |
| `Twitch refused to start the login` | Copy the Client ID again |
| `Twitch refused to renew the login` | Set the app's type to Public, or register a new app with that type |

Whoever follows while the connection is away is not thanked, because Twitch does not tell it again.

## Why

- **One line at a time.** Thanks go before chat's lines and share no gap with them. In exchange only one waits or plays, and what
  happens meanwhile joins the next.
- **The login must be your channel's own.** A moderator's would do for Twitch. But viewers may see the code on stream, and then one of them
  could approve it.
- **A crowd has no names**, because those of follow bots are often made to be read aloud.
- **A resub's message is not read aloud.** Pulse leaves it out until something needs it.
- **Renewing the login.** Twitch takes a refresh token once. So `cache/twitch-login.json` first says that a renewal has begun, and the new
  login is in it before anything uses it. A crash in between may lose the login, and the hub then asks for a new one.
