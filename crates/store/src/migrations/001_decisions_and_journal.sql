-- Dates are microseconds since 1970. Volumes are serial numbers. Paths count from
-- the root of their disk and are text, or a blob if they are not valid Unicode.

CREATE TABLE decisions (
    id          INTEGER PRIMARY KEY,
    decided_at  INTEGER NOT NULL,
    volume      INTEGER NOT NULL,
    source      ANY     NOT NULL,
    -- How it was when the user decided.
    kind        TEXT    NOT NULL,
    files       INTEGER NOT NULL,
    bytes       INTEGER NOT NULL,
    modified    INTEGER NOT NULL,
    created     INTEGER NOT NULL,
    choice      TEXT    NOT NULL
        CHECK (choice IN ('keep', 'set_aside', 'move', 'later', 'withdrawn')),
    destination ANY,
    CHECK ((choice = 'move') = (destination IS NOT NULL))
) STRICT;

CREATE INDEX decisions_by_source ON decisions (volume, source);

-- Changing one's mind is a new decision, not an edit of the previous one.
CREATE TRIGGER decisions_are_not_edited BEFORE UPDATE ON decisions
BEGIN
    SELECT RAISE(ABORT, 'decisions are not edited');
END;

CREATE TRIGGER decisions_are_not_deleted BEFORE DELETE ON decisions
BEGIN
    SELECT RAISE(ABORT, 'decisions are not deleted');
END;

CREATE TABLE batches (
    id         INTEGER PRIMARY KEY,
    -- Also the name of its folder in review.
    label      TEXT    NOT NULL,
    created_at INTEGER NOT NULL,
    -- Null while there is something left to do or to check.
    closed_at  INTEGER
) STRICT;

CREATE TABLE operations (
    id         INTEGER PRIMARY KEY,
    batch      INTEGER NOT NULL REFERENCES batches (id),
    decision   INTEGER REFERENCES decisions (id),
    undoes     INTEGER REFERENCES operations (id),
    volume     INTEGER NOT NULL,
    action     TEXT    NOT NULL
        CHECK (action IN ('create_folder', 'remove_folder', 'move', 'set_aside', 'restore')),
    -- The folder, or where the entry will be.
    target     ANY     NOT NULL,
    -- Only for what changes place: where it was and how it was.
    source     ANY,
    entry_kind TEXT,
    bytes      INTEGER,
    modified   INTEGER,
    created    INTEGER,
    state      TEXT    NOT NULL
        CHECK (state IN ('planned', 'started', 'done', 'verified', 'failed', 'undone')),
    failure    TEXT,
    updated_at INTEGER NOT NULL,
    CHECK ((state = 'failed') = (failure IS NOT NULL)),
    CHECK ((action IN ('create_folder', 'remove_folder')) = (source IS NULL))
) STRICT;

CREATE INDEX operations_by_batch ON operations (batch, state);
CREATE INDEX operations_by_decision ON operations (decision);
CREATE INDEX operations_by_action ON operations (volume, action, state);
