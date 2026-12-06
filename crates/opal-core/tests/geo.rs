//! Offline places: GPS to "Paris, France" and back, from the bundled GeoNames cities.
use opal_core::geo::{find, nearest, PlaceQuery};

#[test]
fn a_point_reads_as_the_big_city_it_is_in() {
    let eiffel = nearest(48.8584, 2.2945).unwrap();
    assert_eq!((eiffel.city, eiffel.country), ("Paris", "France"));
    let shibuya = nearest(35.6595, 139.7005).unwrap();
    assert_eq!(shibuya.country, "Japan");
    assert_eq!(shibuya.city, "Tokyo");
    // A small town far from big cities is still named.
    let place = nearest(64.1466, -21.9426).unwrap();
    assert_eq!((place.city, place.country), ("Reykjavík", "Iceland"));
}

#[test]
fn the_open_ocean_is_nowhere() {
    assert!(nearest(0.0, -30.0).is_none());
}

#[test]
fn names_find_cities_and_countries() {
    assert!(matches!(find("paris"), Some(PlaceQuery::City { name: "Paris", cc: "FR", .. })));
    assert!(matches!(find("Japan"), Some(PlaceQuery::Country { cc: "JP", .. })));
    assert!(matches!(find("new york"), Some(PlaceQuery::City { cc: "US", .. })));
    assert!(matches!(find("united states"), Some(PlaceQuery::Country { cc: "US", .. })));
    assert!(find("the rain").is_none());
    assert!(find("").is_none());
}

#[test]
fn photos_group_by_country_then_city_biggest_first() {
    use opal_core::library::meta::{Facts, Meta};
    let dir = tempfile::tempdir().unwrap();
    let store = opal_core::store::Store::open_in_memory().unwrap();
    store.add_source("lib", dir.path()).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    let at = |name: &str, lat: f64, lon: f64| {
        let h = opal_core::types::ContentHash::from_bytes(name.as_bytes());
        store.upsert_image(&opal_core::store::ImageFile { source_id: src.id.clone(), rel_path: name.into(), content_hash: h.clone(), size: 1, mtime: 1, width: Some(4), height: Some(4) }).unwrap();
        let m = Meta { facts: Facts { lat: Some(lat), lon: Some(lon), orientation: 1, ..Default::default() }, ..Default::default() };
        store.set_meta(&src.id, name, &h, &m).unwrap();
    };
    at("a.jpg", 48.8584, 2.2945); // Paris
    at("b.jpg", 48.8606, 2.3376); // Paris
    at("c.jpg", 43.7034, 7.2663); // Nice
    at("d.jpg", 35.6595, 139.7005); // Tokyo
    at("e.jpg", 0.0, -30.0); // open sea: no place
    let countries = opal_core::geo::places(&store).unwrap();
    type Shape<'a> = Vec<(&'a str, usize, Vec<(&'a str, usize)>)>;
    let shape: Shape =
        countries.iter().map(|c| (c.country.as_str(), c.count, c.cities.iter().map(|x| (x.city.as_str(), x.count)).collect())).collect();
    assert_eq!(shape, [("France", 3, vec![("Paris", 2), ("Nice", 1)]), ("Japan", 1, vec![("Tokyo", 1)])]);
    let paris = &countries[0].cities[0];
    assert!((paris.lat - 48.86).abs() < 0.01 && paris.cover > 0);
}

#[test]
fn a_country_code_picks_among_cities_of_one_name() {
    assert!(matches!(find("Paris, US"), Some(PlaceQuery::City { name: "Paris", cc: "US", .. })));
    assert!(matches!(find("paris, france"), Some(PlaceQuery::City { name: "Paris", cc: "FR", .. })));
    assert!(find("Paris, JP").is_none());
}
