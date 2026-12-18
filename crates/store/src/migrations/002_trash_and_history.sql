-- What left the review folder for the Recycle Bin, or for good when the disk has
-- no Recycle Bin and the user confirmed it twice. Once there, it cannot be undone.
CREATE TABLE trashed (
    operation  INTEGER PRIMARY KEY REFERENCES operations (id),
    trashed_at INTEGER NOT NULL,
    permanent  INTEGER NOT NULL CHECK (permanent IN (0, 1))
) STRICT;

CREATE TRIGGER trashed_is_not_edited BEFORE UPDATE ON trashed
BEGIN
    SELECT RAISE(ABORT, 'what left review is not edited');
END;

CREATE TRIGGER trashed_is_not_deleted BEFORE DELETE ON trashed
BEGIN
    SELECT RAISE(ABORT, 'what left review is not deleted');
END;

CREATE INDEX decisions_by_time ON decisions (decided_at);
