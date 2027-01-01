# The server of Clankemon

**One Cloudflare Worker and one D1 database.** It counts how many people use Clankemon, hands crashes on to Sentry, and keeps the bug reports and wishes that people send. What's sent and why is on [its page](../docs/program/analytics.md).

| File | What it does |
|---|---|
| `src/messages.ts` | The whole list of what may arrive. Anything else is refused |
| `src/reports.ts` | Bug reports and wishes, with a text by a person. They're never counted, and never go to Sentry |
| `src/sentry.ts` | Turns a crash into an event for Sentry |
| `src/sums.ts` | Counts, and deletes single messages after three months |
| `src/dashboard.ts` | The dashboard, only behind [Cloudflare's login](../docs/program/releasing.md#the-dashboard-and-its-login) |
| `src/downloads.ts` | Asks GitHub each hour how often somebody downloaded it. That's public, and needs no key |
| `src/fake.ts` | Made-up numbers for its switch *Fake data* |
| `src/a-day.ts` | How many messages it takes in one day, so that a flood can't cost much |
| `cloudflare.config.ts` | What it needs at Cloudflare. The one of the website is in `website/` |
| `publish.sh` | Publishes both. The maintainer runs it by hand, or [GitHub does after their yes](../docs/program/releasing.md#the-server-for-the-counts) |

## Try it on this computer

No account needed, and nothing leaves the computer:

```sh
just check-server                             # types, tests, and if it could be published
just server                                   # http://localhost:8790
curl -i localhost:8790/send -d '{"message":"first-egg","once":"00000000000000000000000000000001","version":"1.0.0","build":"source","system":"other"}'
curl -i localhost:8790/wish -d '{"once":"00000000000000000000000000000002","version":"1.0.0","build":"source","system":"other","text":"More dogs"}'
curl localhost:8790/cdn-cgi/handler/scheduled # what happens every hour
curl localhost:8790/numbers
# http://localhost:8790/?fake is the dashboard with made-up numbers, and /reports?fake has made-up reports
```

**To see what would go to Sentry,** write `SENTRY_DSN=http://key@localhost:9000/1` into `.dev.vars`, and let something listen on port 9000.

## Start it

**The maintainer publishes it,** and [the list for that](../docs/program/releasing.md#setting-it-up) has the database and the address. Two things are only about this server:

**The program.** Before the release, write the address with `/send` at its end into `ADDRESS` in `crates/clankemon-counts/src/lib.rs`. A test then says which texts have to change.

**Sentry, whenever you want.** Without it, everything else works, and crashes wait in the database, for up to three months.

- Create an organization with its data in the EU. That can't be changed later either.
- Create a project for *Native*.
- In its settings, under *Security & Privacy*, turn on *Prevent Storing of IP Addresses*. It gets none, but this is the second lock.
- Copy the DSN from *Client Keys*, and give it to the Worker. Within a few hours, it hands over every crash that waits:

```sh
just cf workers secrets update SENTRY_DSN --worker clankemon-counts --type secret_text
```

**Sentry needs no files from us.** The names and lines of the functions are already in each crash.

## See if it works

```sh
curl -i https://ADDRESS/send -d '{"message":"first-egg","once":"00000000000000000000000000000001","version":"0.0.1","build":"source","system":"other"}'
just cf d1 query DATABASE --sql "SELECT * FROM messages ORDER BY week DESC LIMIT 20"
```

- **DATABASE** is the `id` in `cloudflare.config.ts`.
- **204** means that it has it. **400** says which field is wrong.
- **The sums** are counted seven minutes after each full hour. Then they're on the dashboard, `https://stats.clankemon.dev`, and as data at `/numbers` there.
- **Crashes that still wait for Sentry:** `SELECT count(*) FROM messages WHERE waits = 1`
- **Crashes without Sentry,** the most common first: `SELECT json_extract(body, '$.place') AS place, json_extract(body, '$.reason') AS reason, count(*) AS n FROM messages WHERE kind = 'crash' GROUP BY 1, 2 ORDER BY n DESC`
- **Delete a bug report or a wish:** `DELETE FROM reports WHERE once = '…'`. After a year, that happens by itself
- **Delete the test again:** `DELETE FROM messages WHERE once = '00000000000000000000000000000001'`
- **If something breaks,** the dashboard has it under *Observability*, without any address of anybody. `just cf observability tail --worker clankemon-counts` shows each request live **with** its IP address, so don't save what it prints.

## Stop or change something

- **Stop one message:** delete it from `LIST` in `src/messages.ts`, and release. The program gets a 400, throws that message away, and goes on.
- **Slow everybody down:** a lower `limit` in `cloudflare.config.ts`. Whoever gets a 429 tries again after 10 minutes, and then less and less often.
- **A new field:** first here, then in the program. The program [asks everybody again](../docs/program/analytics.md#the-step-in-the-first-start) before it sends it.

## Delete everything

```sh
just cf workers delete clankemon-counts
just cf d1 delete DATABASE
```

In Sentry, delete the project. Programs that are out there get no answer, try again less and less often, and never bother anybody with it.
