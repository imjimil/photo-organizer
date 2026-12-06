-- Line boxes of the recognized text (JSON list of TextLine); NULL until read with boxes.
ALTER TABLE ocr ADD COLUMN lines TEXT;
