CREATE TABLE runs (
    id INTEGER PRIMARY KEY,
    started_utc INTEGER NOT NULL,
    demo INTEGER NOT NULL CHECK(demo IN (0,1)),
    requested INTEGER NOT NULL CHECK(requested > 0),
    interval_ms INTEGER NOT NULL,
    timeout_ms INTEGER NOT NULL,
    window INTEGER NOT NULL CHECK(window >= 3),
    interrupted INTEGER NOT NULL CHECK(interrupted IN (0,1))
) STRICT;

CREATE TABLE targets (
    run_id INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    slot INTEGER NOT NULL,
    name TEXT NOT NULL,
    address TEXT NOT NULL,
    error TEXT,
    sent INTEGER NOT NULL,
    received INTEGER NOT NULL,
    avg_ms REAL,
    jitter_ms REAL,
    p50_ms REAL,
    p95_ms REAL,
    p99_ms REAL,
    score INTEGER CHECK(score BETWEEN 0 AND 100),
    PRIMARY KEY (run_id, slot)
) STRICT, WITHOUT ROWID;

-- A NULL latency means a timeout. Zero is a valid RTT.
CREATE TABLE observations (
    run_id INTEGER NOT NULL,
    slot INTEGER NOT NULL,
    sequence INTEGER NOT NULL,
    elapsed_ms INTEGER NOT NULL CHECK(elapsed_ms >= 0),
    rtt_ns INTEGER CHECK(rtt_ns >= 0),
    PRIMARY KEY (run_id, slot, sequence),
    FOREIGN KEY (run_id, slot) REFERENCES targets(run_id, slot) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

PRAGMA application_id = 0x47525445;
PRAGMA user_version = 1;
