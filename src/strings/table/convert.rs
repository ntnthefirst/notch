//! Turning files into other formats.

macro_rules! convert {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// Choices on the Convert page: what the files can be turned into.
            ConvertToJpeg => "JPG", "JPG";
            ConvertToPng => "PNG", "PNG";
            ConvertToBmp => "BMP", "BMP";
            ConvertToTiff => "TIFF", "TIFF";
            ConvertToGif => "GIF", "GIF";
            /// Several pictures become the pages of one PDF.
            ConvertToPdf => "PDF", "PDF";
            ConvertToZip => "ZIP", "ZIP";
            /// Every page of a PDF becomes a picture.
            ConvertPagesToJpeg => "Pagina's als JPG", "Pages as JPG";
            ConvertPagesToPng => "Pagina's als PNG", "Pages as PNG";
            /// Several PDFs become one.
            ConvertMerge => "Samenvoegen", "Merge";
            /// Every page of a PDF becomes a PDF of its own.
            ConvertSplit => "Splitsen", "Split";
            /// A PDF becomes a document that Word can change.
            ConvertToWord => "Word", "Word";
            ConvertToMp4 => "MP4", "MP4";
            ConvertToMp3 => "MP3", "MP3";
            ConvertToM4a => "M4A", "M4A";
            ConvertToWav => "WAV", "WAV";
            ConvertToFlac => "FLAC", "FLAC";
            /// Only the sound of a video is kept.
            ConvertSoundToMp3 => "Geluid als MP3", "Sound as MP3";
            ConvertSoundToM4a => "Geluid als M4A", "Sound as M4A";
            ConvertSoundToWav => "Geluid als WAV", "Sound as WAV";
            ConvertSoundToFlac => "Geluid als FLAC", "Sound as FLAC";

            /// A conversion that went wrong without a clearer reason.
            ConvertFailed => "Omzetten is mislukt.", "The conversion failed.";
            /// A conversion that was started without any file.
            ConvertNothing => "Er is niets om om te zetten.", "There is nothing to convert.";
            /// The folder of the original does not take new files.
            ConvertCannotWrite =>
                "Notch kan in deze map niet schrijven.",
                "Notch cannot write in this folder.";
            /// A helper program ran into its time limit.
            ConvertTooSlow => "Dit duurde te lang en is gestopt.", "This took too long and was stopped.";
            /// Windows normally ships with tar.exe, which makes the ZIP.
            ConvertNoTar =>
                "Zippen lukt niet: tar.exe ontbreekt in Windows.",
                "Cannot zip: tar.exe is missing from Windows.";
            /// tar.exe reads names in the legacy code page of the PC.
            ConvertZipNames =>
                "Zippen lukt niet: een naam heeft tekens die tar.exe niet kent.",
                "Cannot zip: a name has characters that tar.exe does not know.";
            ConvertZipTooMany =>
                "Dat zijn te veel bestanden voor één ZIP.",
                "That is too many files for one ZIP.";
            ConvertZipFailed =>
                "Het ZIP-bestand kon niet gemaakt worden.",
                "The ZIP file could not be made.";
            /// The original is gone, locked or not ours to read.
            ConvertCannotRead =>
                "Dit bestand kan niet gelezen worden.",
                "This file cannot be read.";
            /// No codec on this PC knows the picture.
            ConvertPictureUnknown =>
                "Windows kan deze afbeelding niet openen.",
                "Windows cannot open this picture.";
            /// The PDF does not follow the rules of its format.
            ConvertPdfDamaged => "Deze PDF is beschadigd.", "This PDF is damaged.";
            /// The contents of the PDF are encrypted, with or without a password.
            ConvertPdfLocked =>
                "Deze PDF is beveiligd en kan niet bewerkt worden.",
                "This PDF is protected and cannot be changed.";
            ConvertPdfTooLarge => "Deze PDF is te groot.", "This PDF is too large.";
            /// Splitting a PDF of one page would only copy it.
            ConvertPdfOnePage =>
                "Deze PDF heeft maar één pagina.",
                "This PDF has only one page.";
            /// The name of a file made by merging, before its extension.
            ConvertMergedName => "Samengevoegd", "Merged";
            /// The reader of Windows, which draws the pages, refuses the file.
            ConvertPdfNoView =>
                "Windows kan deze PDF niet openen.",
                "Windows cannot open this PDF.";
            /// Windows has no part that reads the sound or video, or none that
            /// writes the format that was asked.
            ConvertNoCodec =>
                "Windows heeft geen codec voor dit formaat.",
                "Windows has no codec for this format.";
            /// Sound was asked from a video that has none.
            ConvertNoSound => "Deze video heeft geen geluid.", "This video has no sound.";
            /// Sound or video that Windows starts on and then gives up on.
            ConvertMediaFailed =>
                "Windows kon dit bestand niet omzetten.",
                "Windows could not convert this file.";
            /// Office documents need Office or LibreOffice to become a PDF.
            ConvertNoOffice =>
                "Hiervoor heb je Office of LibreOffice nodig.",
                "You need Office or LibreOffice for this.";
            /// Beside the choices for an office document that lack the usual one.
            ConvertPdfNeedsOffice =>
                "Voor PDF heb je Office of LibreOffice nodig.",
                "For PDF you need Office or LibreOffice.";
            /// The office program did not answer in time, most often because it
            /// waits for an answer to a question that nobody can see.
            ConvertOfficeBusy =>
                "Office is bezig of vroeg iets. Probeer het nog eens.",
                "Office is busy or asked something. Try again.";
            /// The document asks for a password.
            ConvertProtected =>
                "Dit bestand is beveiligd met een wachtwoord.",
                "This file is protected with a password.";
            /// The office program opened but could not make the result.
            ConvertOfficeFailed =>
                "Office kon dit bestand niet omzetten.",
                "Office could not convert this file.";
            ConvertDiskFull =>
                "Er is niet genoeg schijfruimte.",
                "There is not enough disk space.";

            /// Above the choices, and before the choice while it is being made.
            ConvertTitle => "Omzetten naar", "Convert to";
            /// Above the progress.
            ConvertBusy => "Bezig met omzetten", "Converting";
            ConvertLooking => "Bestanden bekijken", "Looking at the files";
            /// Beside the choices.
            ConvertKeepsOriginal => "Je origineel blijft staan.", "Your original stays as it is.";
            ConvertCancel => "Annuleren", "Cancel";
            /// The list of the files that were made.
            ConvertDone => "Klaar", "Done";
            /// Opens the folder with the files that were made.
            ConvertShowFolder => "Toon in map", "Show in folder";

            /// A conversion that did not work out, on the small notch and the home
            /// page.
            JobFailed => "Mislukt", "Failed";
            /// Button beside it: go to the tray, where the result is.
            JobShow => "Tonen", "Show";

            /// Files were dropped on Convert while others are being converted.
            ConvertStillBusy =>
                "Dit is nog bezig. Zet de andere bestanden daarna om.",
                "This is still going on. Convert the other files after it.";
        }
    };
}
