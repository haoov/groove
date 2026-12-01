-- The charts of a session's graphs panel, in the order they were added.
CREATE TABLE session_charts (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id  TEXT NOT NULL REFERENCES sessions(id)
                  ON DELETE CASCADE ON UPDATE CASCADE,
    title       TEXT NOT NULL,
    unit        TEXT NOT NULL DEFAULT '',
    promql      TEXT NOT NULL,
    contexts    TEXT NOT NULL,
    origin      TEXT NOT NULL,
    added_at    INTEGER NOT NULL
);
CREATE INDEX session_charts_by_session ON session_charts(session_id, id);

-- The one range every chart of a session shares, as JSON.
CREATE TABLE session_chart_range (
    session_id  TEXT PRIMARY KEY REFERENCES sessions(id)
                  ON DELETE CASCADE ON UPDATE CASCADE,
    range       TEXT NOT NULL
);
