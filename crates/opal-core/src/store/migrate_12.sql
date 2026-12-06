-- A crop per photo: "x y w h", fractions of the picture after its turns; applied to Opal's copies only.
ALTER TABLE marks ADD COLUMN crop TEXT;
