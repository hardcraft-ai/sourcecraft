# Forms for editing the database

The catalogue in a PostgreSQL database ([docs/database.md](../docs/database.md)) can be edited in a browser with
[FormCraft](https://github.com/hardcraft-ai/formcraft): a table to search and filter, and a form per record, both drawn
from the schemas in this folder. The database's own triggers keep each row's version, change time, writer and history,
so an edit made here is the same as one made by the command.

| Schema | Table | What |
|---|---|---|
| `part.json` | `part` (+ `part_link`, `alternate`, `part_rev`, `pcn`, `notice`) | a part and its facts, links, alternates, revisions and notices |
| `offer.json` | `offer` (+ `offer_break`) | a seller's offer for a part, with its price breaks |

The schemas were made with FormCraft's generator from the database's tables, then given labels in English and Finnish.
After a migration that changes these tables, run the generator into a folder of its own and carry the new fields
over by hand (labels and order stay as they are here):

```sh
node node_modules/formcraft/tools/schema-from-db.mjs --schema sourcecraft --table part --table offer --context org --out /tmp/forms
```

## Running it

FormCraft's PostgreSQL backend serves these forms; one server per organisation, because the organisation (`org`)
of every row it reads and writes comes from the server, never from the browser:

```sh
npm install formcraft@github:hardcraft-ai/formcraft
# build the page with these schemas (vite.config.js: formcraftConfig({ schemas: 'forms' }), see FormCraft's README)
FC_BACKEND=node_modules/formcraft/server/postgres.mjs FC_SCHEMAS=forms \
FC_DATABASE_URL=postgresql://… FC_PG_SCHEMA=sourcecraft FC_CONTEXT=<org> FC_PG_WHO_SETTING=sourcecraft.who \
node node_modules/formcraft/server/http.mjs --dist dist --user-header X-Remote-User --trust <gateway address>
```

The server has no sign-in of its own: put it behind a gateway that signs people in and passes the user's name in the
header (`--user-header`); it is believed only from the `--trust` addresses, and it is the writer the triggers record
(`formcraft:<user>`). Everything the forms change is shown by the web view as before.

A part's page in the web view links to its record here (**Edit**) when the site serves the forms under `edit/`
(the page asks `edit/api/user` once; only a FormCraft server answers it with JSON).
