-- NULL keeps the original on every page, without removing existing translations.
ALTER TABLE media ADD COLUMN translation_source TEXT;

-- Each translation is a regular file with its own versions and moderation.
CREATE TABLE media_translations (
    original_id UUID NOT NULL REFERENCES media(id) ON DELETE CASCADE,
    locale TEXT NOT NULL,
    translated_id UUID NOT NULL UNIQUE REFERENCES media(id) ON DELETE CASCADE,
    PRIMARY KEY (original_id, locale),
    CHECK (original_id <> translated_id)
);
