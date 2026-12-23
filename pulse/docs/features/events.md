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
| `who` | `main` | Who says thanks, like `["ene", "shintaro"]`. Several take turns, see [who does what](persona.md#who-does-what) |
| `phrasebook` | `"phrasebook.toml"` | The file whose `[events]` table has your lines, next to `pulse.toml` |

Without your own lines they use built-in ones in English. To write your own, remove the `#` in front of `[events]` at the end of
`phrasebook.toml` and in front of the lines that you want to change:

| List | For | Is filled in |
|---|---|---|
| `sub` | a new sub | `{name}` |
| `resub` | a sub that goes on | `{name}`, `{months}` |
| `gift` | one gift sub | `{name}`, `{to}` |
| `gifts` | several gift subs at once | `{name}`, `{count}` |
| `raid` | a raid | `{name}`, `{count}` |
| `follow` | a new follower | `{name}` |
| `follows` | a crowd of new followers | `{count}` |
| `also` | what is added when several things happen at once | `{names}` |

A list replaces the built-in lines for that event, and with `[]` nobody says anything about it. `someone` is the word for a giver
who stays anonymous. A name with something from `deny` is not thanked.

## If it does not work

`http://127.0.0.1:7777/healthz` says after `no follows:` what is wrong, and so does the hub's window.

| What you see | What to do |
|---|---|
| `nobody has logged in on Twitch` | Open the address in the hub's window. Each code is good for 30 minutes, and then a new one is shown |
| `approved with another account` | Open the new address with your channel's account. A moderator's account does not count |
| `the login on Twitch no longer holds` | You disconnected the app, changed your password, or the hub was stopped during a renewal. Log in again |
| `Twitch refused to start the login` | Copy the Client ID again |
| `Twitch refused to renew the login` | Set the app's type to Public, or register a new app with that type |

Whoever follows while the connection is away is not thanked, because Twitch does not tell it again.
