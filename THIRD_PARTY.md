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

## Marks on app tiles

A tile shows which app something comes from: a media source, a
notification, a call, a clipboard entry, an app to open. For a few apps the
plan was to show the mark of their maker, in one colour. A mark belongs to
its owner whatever licence the drawing carries, so each one was decided on
the owner's own published terms. The rule:

- the shape is in the collection it would come from, at the version named
  below;
- the owner's terms, as read, allow anyone to show the mark to refer or
  link to the owner's own app, without asking first;
- the owner offers or allows a version in one colour, white on a dark
  ground, so nothing has to be altered.

Where any of this failed or could not be confirmed, no mark is shipped. The
app then gets what every other app gets: its own icon as Windows has it,
drawn in gray. Windows hands that icon over when the tile is drawn; it is
never stored or shipped.

Terms were read on 29 and 30 December 2026. They change: read them again
before adding a mark, and remove a mark when its owner asks.

### Collection

[Simple Icons](https://github.com/simple-icons/simple-icons), release
16.42.0 of 27 December 2026. The collection is released under
[CC0 1.0](https://github.com/simple-icons/simple-icons/blob/16.42.0/LICENSE.md).
Its [disclaimer](https://github.com/simple-icons/simple-icons/blob/16.42.0/DISCLAIMER.md)
says that this does not make every icon in it free of rights, that the
marks stay with their owners, and that users have to read each brand's
guidelines and seek the permissions they need. That is what the table
below records.

### Shipped

| Brand | File | Source | Terms | Shown for |
|---|---|---|---|---|
| GitHub | `assets/appicons/github.svg` | [`icons/github.svg`](https://github.com/simple-icons/simple-icons/blob/16.42.0/icons/github.svg) of Simple Icons 16.42.0, path data unaltered | [GitHub logo guidelines](https://brand.github.com/foundations/logo), [GitHub logo policy](https://docs.github.com/en/site-policy/other-site-policies/github-logo-policy) | GitHub Desktop |

GITHUB and the Invertocat are trademarks of GitHub, Inc. Notch is not
affiliated with, sponsored by or endorsed by GitHub.

How the mark is used, against what the guidelines ask:

- It is shown only on the tile of GitHub's own app, where it leads to that
  app. The guidelines list linking to GitHub among the uses of the mark.
- It is drawn in white on a dark tile, the shape as published, scaled
  evenly and never stretched, cut or combined with anything.
- Half its size stays free on every side, inside the tile. The guidelines
  give the clear space in a drawing that could not be read; half the mark
  is the cautious choice.
- It is one small tile among others and never stands for Notch.

One point is open. The same page also says not to use GitHub's logos
without prior written permission, beside its list of uses it allows. This
project reads the list as the permission for those uses. Whoever publishes
Notch should read the page again and decide; taking the mark out is one
file and one row in `src/appicons/brand.rs`.

### Looked at and not shipped

"In the collection" means: in Simple Icons 16.42.0.

| Brand | Source | Terms read | Decision | Reason |
|---|---|---|---|---|
| Spotify | In the collection | [Design guidelines](https://developer.spotify.com/documentation/design), [Developer Terms](https://developer.spotify.com/terms) | Own icon | The right to use Spotify's marks is given to developers who use the Spotify platform, to show that use. Notch learns what is playing from Windows, not from Spotify. Should that change: white icon on a dark ground, never under 21 px, half its height free around it, unaltered. |
| YouTube | In the collection | [Brand request form](https://support.google.com/youtube/contact/brand_request), [API branding guidelines](https://developers.google.com/youtube/terms/branding-guidelines) | Own icon | YouTube asks for its approval before its logo or icon is used. The branding guidelines cover clients of its API, which Notch is not. |
| Chrome | In the collection | [Google brand terms](https://about.google/brand-resource-center/brand-terms/), [partner terms](https://partnermarketinghub.withgoogle.com/brands/google/trademarks-and-terms/terms-and-conditions/) | Own icon | Google's terms ask for a request for approval before its logos are used. The Chrome guidelines are behind a sign-in and could not be read. No version in one colour was found. |
| Gmail | In the collection | Same Google terms | Own icon | As for Chrome. |
| Edge | Removed from the collection in 13.0.0 | [Removal notice](https://github.com/simple-icons/simple-icons/issues/11236), [change](https://github.com/simple-icons/simple-icons/pull/10019) | Own icon | The collection removed Microsoft's marks after a notice from Microsoft's legal team: its trademark terms do not allow the use without permission. |
| Teams | Removed in 13.0.0 | Same notice | Own icon | As for Edge. |
| Outlook | Removed in 13.0.0 | Same notice | Own icon | As for Edge. |
| VS Code | Removed in 13.0.0 | Same notice | Own icon | As for Edge. |
| Firefox | In the collection | [Mozilla trademark policy](https://www.mozilla.org/en-US/foundation/trademarks/policy/), [Firefox brand guidelines](https://brand.mozilla.com/d/5UkPdpbtt8LS/visual-elements) | Own icon | The logo may be shown to refer to Firefox, but not modified, and the symbol in one colour is kept for the few cases where full colour cannot be used at all. A tile that is one colour by choice is not such a case. |
| Brave | In the collection | [Terms of use](https://brave.com/terms-of-use/) | Own icon | Brave's logos may not be used without its prior written consent. |
| Discord | In the collection | [Brand guidelines](https://discord.com/branding) | Own icon | Permission is needed for every use but the ones listed, which are saying that you use Discord or have a server there. A tile for the app is not among them. |
| WhatsApp | In the collection | [Brand guidelines](https://www.meta.com/brand/resources/whatsapp/whatsapp-brand/) | Own icon | Only the files from Meta's own site may be used, with no change to their colours. A white version could not be confirmed there. Worth a second look with the official logo pack in hand. |
| Zoom | In the collection | [Brand guidelines](https://explore.zoom.us/docs/en-us/brandguidelines.html) | Own icon | Zoom's logos and icons need a written licence or its express permission. |
| Slack | Removed from the collection in 16.0.0 | [Removal](https://github.com/simple-icons/simple-icons/pull/13503) | Own icon | The collection removed the marks of Salesforce, which owns Slack: its trademark guidelines forbid any alteration and any passing on of the rights. |
| VLC | In the collection | [VideoLAN legal page](https://www.videolan.org/legal.html) | Own icon | The cone is a registered trademark and VideoLAN publishes no terms for showing it in another program. A silhouette in one colour would also be a changed version of it. |
| Apple Music | In the collection | [Identity guidelines](https://marketing.services.apple/apple-music-identity-guidelines) | Own icon | Apple approves its icon in colour and in black, and asks not to make other versions. White on dark is not among them. |
| Steam | In the collection | [Branding page for partners](https://partner.steamgames.com/doc/marketing/branding) | Own icon | The page is written for partners and keeps Valve's right to approve each use. Its guideline document could not be read, so a white version is unconfirmed. Worth a second look. |
| Claude | In the collection | [Trademark guidelines](https://www.anthropic.com/legal/trademark-guidelines) | Own icon | Anthropic's marks may be used only as it permits and in material it approved beforehand, with no change of colour. |
| OpenAI | Removed from the collection in 16.0.0 | [Removal](https://github.com/simple-icons/simple-icons/pull/13944) | Own icon | The collection removed the mark because no permission had been obtained. |

None of these apps has a row in `src/appicons/brand.rs`: a row exists
only for a mark that is shipped.

The gray icon is not a way around an owner's terms. It is the picture the
app itself registered with Windows, shown small to say where something
comes from, as Windows does in its own lists. Still, for an app whose icon
is nothing but its mark, the gray version is that mark without its colour.
Whoever publishes Notch should know that. The gray is made in one place,
`src/appicons/gray.rs`.

### Adding a mark later

1. Get the owner's permission, or find terms that meet the rule above, and
   note them here with the date.
2. Put the shape in `assets/appicons/<name>.svg`: one path, the path data
   exactly as published, `fill="currentColor"`, and a comment that names
   the source. The build turns it into path data and refuses anything else
   in the file.
3. Add a row to the table in `src/appicons/brand.rs` with the names
   Windows gives the app.
