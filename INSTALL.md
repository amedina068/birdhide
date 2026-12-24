# Install Birdhide: instructions for an AI agent

You are an AI agent with a shell on a Linux server. Do the steps in this order.

## Rules

- Never delete the volume `birdhide`. It holds the database and the application key.
- Never print an API key or the setup URL in a public place. Give them only to the human.
- If a command fails two times with the same error, stop. Tell the human the error.

## 1. Ask the human

Ask for these values in one message. Do not guess them.

| Value | Example | Note |
|---|---|---|
| Domain of the dashboard | `stats.example.com` | Empty means `localhost`. |
| Sites to measure | `example.com` | One or more domains. |
| Time zone of the reports | `America/Mexico_City` | The default is `UTC`. |

If the human gives a domain, its DNS record must point to this server.

## 2. Examine the server

```sh
docker version --format '{{.Server.Version}}'
ss -ltn '( sport = :80 or sport = :443 )'
```

- If Docker is not installed, ask the human for approval to install it.
- If a process uses port 80 or 443, use the proxy mode in step 3.

## 3. Start the container

With a domain and free ports:

```sh
curl -fsSL https://raw.githubusercontent.com/amedina068/birdhide/main/install.sh \
  | bash -s -- --domain=stats.example.com --non-interactive
```

With a domain behind another web server:

```sh
curl -fsSL https://raw.githubusercontent.com/amedina068/birdhide/main/install.sh \
  | bash -s -- --domain=stats.example.com --proxy --non-interactive
```

For localhost:

```sh
curl -fsSL https://raw.githubusercontent.com/amedina068/birdhide/main/install.sh \
  | bash -s -- --non-interactive
```

If the script fails, stderr has an `Error:` line and a `Fix:` line. Do the fix, then run the command again.

In the proxy mode, Birdhide listens on `127.0.0.1:8080`. Show the human a site config that sends the domain to this address with the headers `Host`, `X-Forwarded-For` and `X-Forwarded-Proto`. Ask for approval before you change the web server.

## 4. Give the setup URL to the human

The last line of the script has the setup URL. To print it again, run this command:

```sh
docker exec birdhide birdhide setup:url
```

The human opens the URL and creates the account. The URL stops after the first account.

## 5. Add the sites

```sh
docker exec birdhide birdhide site:add example.com --timezone=America/Mexico_City
```

The command prints the script tag. Put the tag in the `<head>` of each page of the site.

## 6. Make sure that it works

1. Open a page of the site in a browser. Do not use `curl` or an automated browser, because Birdhide ignores bots. The script also ignores `localhost`.
2. Create an API key and read the visitors:

   ```sh
   KEY=$(docker exec birdhide birdhide key:create agent)
   curl -s -H "Authorization: Bearer $KEY" \
     "https://stats.example.com/api/v1/stats/realtime/visitors?site_id=example.com"
   ```

The answer must be `1` or more.

If the answer is `0`, run `docker exec birdhide birdhide doctor`. It prints the problems and how to correct them.

## 7. Connect the MCP server

If the human wants to ask an AI agent about the visitors, connect the MCP server with the API key:

```sh
claude mcp add --transport http birdhide https://stats.example.com/mcp --header "Authorization: Bearer $KEY"
```

## Update

Run the install command again with the same options. The script keeps the volume. If the new version does not start, the old container starts again.
