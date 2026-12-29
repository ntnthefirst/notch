use super::*;

fn shape(text: &str) -> Option<Shape> {
    parse(text).map(|address| address.shape)
}

#[test]
fn belgian_addresses_are_recognised() {
    for text in [
        "Naamsestraat 22, 3000 Leuven",
        "Naamsestraat 22\n3000 Leuven",
        "Kerkstraat 5\r\n3000 Leuven\r\n",
        "Bondgenotenlaan 15 bus 3, 3000 Leuven",
        "Grote Markt 1, 1000 Brussel",
        "Sint-Pietersnieuwstraat 25, 9000 Gent",
        "Brusselsesteenweg 100/2, 3080 Tervuren",
        "Rue de la Loi 16, 1040 Bruxelles",
        "16 Rue de la Loi, 1040 Bruxelles",
        "Chauss\u{e9}e de Wavre 12A\n1050 Ixelles",
        "Rue de l'\u{c9}glise 5, 4000 Li\u{e8}ge",
        "Chauss\u{e9}e d\u{2019}Alsemberg 10, 1180 Uccle",
        "KU Leuven\nNaamsestraat 22\n3000 Leuven\nBelgi\u{eb}",
        "Jan Peeters, Dorp 4, 2400 Mol",
    ] {
        assert_eq!(shape(text), Some(Shape::Belgian), "{text:?}");
    }
}

#[test]
fn a_belgian_street_without_a_street_word_needs_more_proof() {
    assert_eq!(shape("Meir 12, 2000 Antwerpen"), None);
    assert_eq!(shape("Meir 12, B-2000 Antwerpen"), Some(Shape::Belgian));
    assert_eq!(
        shape("Meir 12, 2000 Antwerpen, Belgi\u{eb}"),
        Some(Shape::Belgian)
    );
    assert_eq!(
        shape("Meir 12\n2000 Antwerpen\nBELGIUM"),
        Some(Shape::Belgian)
    );
}

#[test]
fn dutch_addresses_are_recognised() {
    for text in [
        "Damrak 1, 1012 LG Amsterdam",
        "Damrak 1\n1012LG Amsterdam",
        "Damrak 1 1012 LG Amsterdam",
        "Lange Voorhout 8, 2514 ED Den Haag",
        "Markt 2, 5211 JV 's-Hertogenbosch",
        "Jan Jansen\nPostbus 123\n1000 AA Amsterdam\nNederland",
        "Kerkstraat 12a, 3581 RD Utrecht, The Netherlands",
    ] {
        assert_eq!(shape(text), Some(Shape::Dutch), "{text:?}");
    }
}

#[test]
fn american_addresses_are_recognised() {
    for text in [
        "1600 Pennsylvania Avenue NW, Washington, DC 20500",
        "1600 Pennsylvania Avenue NW\nWashington, DC 20500",
        "350 Fifth Avenue, New York, NY 10118-0110",
        "1 Infinite Loop\nCupertino, CA 95014\nUSA",
        "1600 Amphitheatre Parkway Mountain View CA 94043",
        "123 Main St\nSpringfield IL 62704",
        "Jane Doe\n123 Main St\nApt 4B\nSpringfield, IL 62704",
        "Acme Inc.\n500 W. 2nd St, #12, Austin, TX 78701, United States",
        "221B Baker Street, Springfield, MA 01103",
    ] {
        assert_eq!(shape(text), Some(Shape::American), "{text:?}");
    }
}

#[test]
fn the_query_is_the_address_on_one_line() {
    let address = parse("KU Leuven\n Naamsestraat 22 \n\n3000 Leuven\nBelgi\u{eb}").unwrap();
    assert_eq!(
        address.query(),
        "KU Leuven, Naamsestraat 22, 3000 Leuven, Belgi\u{eb}"
    );
    let address = parse("  Damrak 1, 1012 LG Amsterdam ").unwrap();
    assert_eq!(address.query(), "Damrak 1, 1012 LG Amsterdam");
}

#[test]
fn an_address_needs_a_street_a_number_a_postcode_and_a_place() {
    for text in [
        "",
        "Leuven",
        "3000 Leuven",
        "Naamsestraat 22",
        "Naamsestraat 22, Leuven",
        "Naamsestraat, 3000 Leuven",
        "Naamsestraat 22, 3000",
        "Naamsestraat 22 3000 Leuven",
        "1012 LG Amsterdam",
        "Damrak, 1012 LG Amsterdam",
        "Damrak 1, 1012 lg Amsterdam",
        "Damrak 1, 0012 LG Amsterdam",
        "Damrak 1, 1012 LGX Amsterdam",
        "Washington, DC 20500",
        "New York, NY",
        "1600 Pennsylvania Avenue NW, Washington",
        "1600 Pennsylvania Avenue NW, Washington, XX 20500",
        "1600 Pennsylvania Avenue NW, Washington, DC 2050",
        "1600 Pennsylvania Avenue NW, Washington, dc 20500",
        "Pennsylvania Avenue, Washington, DC 20500",
    ] {
        assert_eq!(shape(text), None, "{text:?}");
    }
}

#[test]
fn ordinary_text_with_numbers_is_not_an_address() {
    for text in [
        "Totaal 22, 3000 stuks",
        "Hoofdstuk 3, 2024 Editie",
        "Versie 2, 2025 Update",
        "Bestelling 22 3000 Leuven",
        "Hello, world",
        "Dear John,\nSee you at 5.",
        "a, b, c",
        "1, 2, 3",
        "Adres: Naamsestraat 22, 3000 Leuven",
        "Naamsestraat 22, 3000 Leuven!",
        "Kom je naar Naamsestraat 22, 3000 Leuven?",
        "Naamsestraat 22, 3000 Leuven, Nederland",
        "Naamsestraat 22, 3000 Leuven, Belgi\u{eb}, Europa",
        "Naamsestraat 22, 3000 Leuven \u{1f3e0}",
        "Ik woon in de Kerkstraat, op nummer 5, in 3000 Leuven",
        "een, twee, drie, vier, vijf, zes, zeven, acht",
    ] {
        assert_eq!(shape(text), None, "{text:?}");
    }
}

#[test]
fn too_many_lines_or_too_much_text_is_not_an_address() {
    let names = "Jan\nPiet\nKlaas\n";
    assert_eq!(shape(&format!("{names}Kerkstraat 5\n3000 Leuven")), None);
    let long_name = "A".repeat(ADDRESS_MAX_LENGTH);
    assert_eq!(
        shape(&format!("{long_name}\nKerkstraat 5\n3000 Leuven")),
        None
    );
}

#[test]
fn the_text_stays_out_of_debug_output() {
    let address = parse("Naamsestraat 22, 3000 Leuven").unwrap();
    assert_eq!(format!("{address:?}"), "Address(Belgian, ..)");
}
