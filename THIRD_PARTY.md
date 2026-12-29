# Third parties

Notch contacts a server only for a calendar link or a widget source that
you added yourself. Nothing is sent on its own: no telemetry and no update
check.

## Services used by the shipped widgets

Two of the widgets that come with Notch fetch data. Neither is on until you
enable it and fill in the place or the repository. Both services are public
and need no key. A request carries no cookie, no account and nothing about
you beyond what any request shows a server: your IP address and the name
and version of the app.

### Open-Meteo

- Used by: the weather widget (`assets/widgets/weather.json`).
- Address: `https://api.open-meteo.com/v1/forecast`
- Sent: the latitude and longitude you filled in.
- Terms: free for non-commercial use, without a key. Weather data by
  [Open-Meteo.com](https://open-meteo.com/), licensed under
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- Notch asks at most once every five minutes per widget; the shipped
  widget asks every thirty minutes.

### GitHub REST API

- Used by: the GitHub stars widget (`assets/widgets/github-stars.json`).
- Address: `https://api.github.com/repos/{owner}/{repo}`
- Sent: the owner and the name of the repository you filled in.
- Terms: the [GitHub Terms of Service](https://docs.github.com/site-policy/github-terms/github-terms-of-service).
  Requests are made without an account, which GitHub limits to sixty per
  hour for each IP address; the shipped widget asks once an hour.
- The widget's button opens the repository's page on `https://github.com/`
  in your browser.

GitHub is a trademark of GitHub, Inc. Notch is not affiliated with or
endorsed by GitHub or Open-Meteo.
