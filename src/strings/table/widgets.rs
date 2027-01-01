//! Widgets, their sources and what can be wrong with them.

macro_rules! widgets {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// Stands where a widget has no value to show.
            WidgetNoValue => "\u{2014}", "\u{2014}";
            WidgetYes => "ja", "yes";
            WidgetNo => "nee", "no";
            /// Short forms after a rounded number: 12k, 3,4 mln.
            NumberThousand => "k", "k";
            NumberMillion => "mln", "M";
            NumberBillion => "mld", "B";
            NumberTrillion => "bln", "T";

            /// A widget file that is not JSON. Followed by the line number.
            WidgetNotJson =>
                "Dit is geen geldige JSON. Kijk bij regel",
                "This is not valid JSON. Look at line";
            WidgetTooLarge => "De widget is te groot.", "The widget is too large.";
            // What is wrong with one field of a widget. Each follows the path of
            // the field, as in "elements[0].value: moet tekst zijn".
            WidgetNeedsObject => "moet een object zijn", "must be an object";
            WidgetNeedsText => "moet tekst zijn", "must be text";
            WidgetNeedsNumber => "moet een getal zijn", "must be a number";
            WidgetNeedsWhole => "moet een geheel getal zijn", "must be a whole number";
            WidgetNeedsList => "moet een lijst zijn", "must be a list";
            WidgetMissing => "ontbreekt", "is missing";
            WidgetUnknownField => "is een onbekend veld", "is an unknown field";
            WidgetEmpty => "mag niet leeg zijn", "must not be empty";
            /// Followed by the highest number of characters.
            WidgetTooLong =>
                "heeft te veel tekens, hoogstens",
                "has too many characters, at most";
            /// Followed by the highest number of items.
            WidgetTooMany => "heeft te veel items, hoogstens", "has too many items, at most";
            /// Followed by the lowest and the highest value.
            WidgetRange => "valt buiten het bereik", "is outside the range";
            /// Followed by the values that are allowed.
            WidgetOneOf => "moet een van deze zijn:", "must be one of:";
            WidgetCharacters =>
                "bevat tekens die niet kunnen",
                "contains characters that are not allowed";
            WidgetBadId =>
                "mag alleen kleine letters, cijfers, - en _ bevatten",
                "may only contain lowercase letters, digits, - and _";
            WidgetBadName =>
                "moet een naam zijn in kleine letters, cijfers en _",
                "must be a name in lowercase letters, digits and _";
            WidgetOpenOrAction =>
                "heeft open of action nodig, niet allebei",
                "needs open or action, not both";
            WidgetNeedsSource =>
                "gebruikt gegevens, maar de widget heeft geen bron",
                "uses data, but the widget has no source";
            WidgetNoRefresh =>
                "kan alleen met een bron die ververst",
                "only works with a source that refreshes";
            WidgetNeedsChecklist =>
                "kan alleen met de bron checklist",
                "only works with the checklist source";
            WidgetNoChecks =>
                "heeft minstens een item met check nodig",
                "needs at least one item with check";
            WidgetDuplicate => "komt twee keer voor", "appears twice";
            WidgetTooDeep => "is te diep genest", "is nested too deeply";
            WidgetBadDate =>
                "moet een datum zijn zoals 2027-01-31 of 2027-01-31T09:30",
                "must be a date like 2027-01-31 or 2027-01-31T09:30";
            WidgetDateOrder => "moet voor de einddatum liggen", "must be before the end date";
            WidgetLanguages => "heeft zowel nl als en nodig", "needs both nl and en";
            WidgetOnePlaceholder =>
                "moet een getal zijn of precies een {{pad}}",
                "must be a number or exactly one {{path}}";
            WidgetNewer =>
                "is van een nieuwere versie van Notch",
                "is from a newer version of Notch";
            WidgetMinMax => "moet kleiner zijn dan max", "must be smaller than max";

            TemplateUnclosed => "heeft een {{ zonder }}", "has a {{ without }}";
            TemplateBadPath => "heeft een pad dat niet klopt", "has a path that is not valid";
            TemplateUnknownFilter =>
                "gebruikt een filter dat niet bestaat",
                "uses a filter that does not exist";
            TemplateBadArgument =>
                "geeft een filter een waarde die niet kan",
                "gives a filter a value it cannot take";
            TemplateUnknownParam =>
                "gebruikt een parameter die niet bestaat",
                "uses a parameter that does not exist";
            TemplateTooMany => "heeft te veel {{...}}", "has too many {{...}}";
            TemplateParamFilter =>
                "kan geen filter op een parameter zetten",
                "cannot put a filter on a parameter";
            TemplateDataHere =>
                "kan hier geen gegevens gebruiken, alleen parameters",
                "cannot use data here, only parameters";

            UrlTooLong => "is een te lange link", "is too long a link";
            UrlNotHttps => "moet met https:// beginnen", "must start with https://";
            UrlCredentials =>
                "mag geen gebruikersnaam of wachtwoord bevatten",
                "must not contain a user name or password";
            UrlBadHost => "heeft een adres dat niet klopt", "has an address that is not valid";
            UrlLocal =>
                "wijst naar deze computer of je eigen netwerk",
                "points to this computer or your own network";
            UrlBadPort => "heeft een poort die niet klopt", "has a port that is not valid";
            UrlBadCharacter =>
                "bevat tekens die niet in een link kunnen",
                "contains characters that cannot be in a link";
            UrlFragment => "mag geen # bevatten", "must not contain a #";
            UrlDots =>
                "mag geen . of .. als deel van het pad hebben",
                "must not have . or .. as a part of the path";

            SourceTimeout => "De bron antwoordde niet op tijd.", "The source did not answer in time.";
            SourceTooLarge => "De bron stuurde te veel gegevens.", "The source sent too much data.";
            SourceUnreachable => "De bron is niet bereikbaar.", "The source cannot be reached.";
            SourceInsecure =>
                "De verbinding met de bron is niet veilig.",
                "The connection to the source is not secure.";
            SourceLocal =>
                "De bron wijst naar je eigen netwerk. Dat mag niet.",
                "The source points to your own network. That is not allowed.";
            SourceFailed => "De bron ophalen is mislukt.", "Fetching the source failed.";
            /// Followed by the status code the server answered with.
            SourceStatus => "De bron gaf een fout:", "The source returned an error:";
            SourceRedirect =>
                "De bron verwijst door naar een adres dat niet mag.",
                "The source redirects to an address that is not allowed.";
            SourceTooManyRedirects =>
                "De bron verwijst te vaak door.",
                "The source redirects too many times.";
            SourceNotJson =>
                "De bron stuurde geen geldige JSON.",
                "The source did not send valid JSON.";

            WidgetsFull =>
                "Er zijn te veel widgets. Verwijder er eerst een.",
                "There are too many widgets. Remove one first.";
            WidgetNotFound => "Deze widget bestaat niet.", "This widget does not exist.";
            WidgetNotSaved =>
                "De widget kon niet opgeslagen worden.",
                "The widget could not be saved.";
            WidgetNotRemoved =>
                "De widget kon niet verwijderd worden.",
                "The widget could not be removed.";
            WidgetBadFileName =>
                "De bestandsnaam is geen geldige id.",
                "The file name is not a valid id.";
            WidgetIdMismatch =>
                "De id komt niet overeen met de bestandsnaam.",
                "The id does not match the file name.";
            WidgetUnreadable =>
                "Het bestand kon niet gelezen worden.",
                "The file could not be read.";

            // The widgets page.
            WidgetsEmpty => "Nog geen widgets", "No widgets yet";
            WidgetsEmptyHint => "Kies er een, of laat je AI er een maken.",
                "Pick one, or have your AI make one.";
            WidgetsPick => "Widget kiezen", "Pick a widget";
            WidgetsLoading => "Widgets laden", "Loading widgets";
            WidgetsPrevious => "Vorige widgets", "Previous widgets";
            WidgetsNext => "Volgende widgets", "Next widgets";
            WidgetsAdd => "Widgets toevoegen of weghalen", "Add or remove widgets";
            WidgetsBack => "Terug", "Back";
            WidgetsAddThis => "Toevoegen", "Add";
            WidgetsRemoveThis => "Weghalen", "Remove";
            WidgetsCancel => "Annuleren", "Cancel";
            /// The button to take any widget away, also one of your own.
            WidgetsRemoveAny => "Widgets weghalen", "Remove widgets";
            /// The second press that does it.
            WidgetsRemoveSure => "Zeker?", "Sure?";
            /// After a number: cards that do not fit.
            WidgetsMore => "niet getoond", "not shown";
            /// After how long ago a widget was last up to date: "2 u oud".
            WidgetsAgeOld => "oud", "old";
            WidgetsGalleryWeather => "Weer", "Weather";
            WidgetsGalleryWeatherNote => "Van open-meteo.com", "From open-meteo.com";
            WidgetsGalleryCountdown => "Aftellen", "Countdown";
            WidgetsGalleryCountdownNote => "Dagen tot een datum", "Days until a date";
            WidgetsGalleryChecklist => "Checklist", "Checklist";
            WidgetsGalleryChecklistNote => "Vink je dag af", "Tick off your day";
            WidgetsGalleryStars => "GitHub-sterren", "GitHub stars";
            WidgetsGalleryStarsNote => "Van api.github.com", "From api.github.com";
            WidgetsGalleryHealth => "Deze pc", "This PC";
            WidgetsGalleryHealthNote => "Processor en geheugen", "Processor and memory";
            WidgetsParamPlace => "Plaats", "Place";
            WidgetsParamLatitude => "Breedtegraad", "Latitude";
            WidgetsParamLongitude => "Lengtegraad", "Longitude";
            WidgetsParamOwner => "Eigenaar", "Owner";
            WidgetsParamRepo => "Repository", "Repository";
            WidgetsParamName => "Naam", "Name";
            WidgetsParamDate => "Datum (jjjj-mm-dd)", "Date (yyyy-mm-dd)";
            /// Before the name of the server a widget will ask.
            WidgetsAsks => "Notch haalt dan gegevens op bij", "Notch will then get data from";
            /// Over what is wrong with a file in the widget folder.
            WidgetsNotAWidget => "Dit bestand is geen widget.", "This file is not a widget.";
            /// On a card that waits for its server.
            WidgetsFetching => "Ophalen", "Fetching";
        }
    };
}
