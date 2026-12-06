# Place data

- `places.tsv`: every city of 15,000+ people from GeoNames `cities15000` (name, ASCII name, country code,
  latitude, longitude, population). GeoNames, https://www.geonames.org, CC BY 4.0.
- `countries.tsv`: ISO country code and name, from GeoNames `countryInfo.txt` (CC BY 4.0).

The map outline (`frontend/src/lib/land.ts`) is Natural Earth 1:110m land, public domain.

To refresh, download `cities15000.zip` and `countryInfo.txt` from https://download.geonames.org/export/dump/
and keep those columns, tab-separated, latitude and longitude to three decimals.
