-- A database written by Conexus v0.1.0 (schema version 5), made with
-- `conexus read glossary.md --no-model --yes`. Used to prove an old file opens
-- and moves forward with nothing lost.
PRAGMA foreign_keys=OFF;
BEGIN TRANSACTION;
CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY);
INSERT INTO schema_migrations VALUES(1);
INSERT INTO schema_migrations VALUES(2);
INSERT INTO schema_migrations VALUES(3);
INSERT INTO schema_migrations VALUES(4);
INSERT INTO schema_migrations VALUES(5);
CREATE TABLE lifecycle_status (
    id TEXT PRIMARY KEY,
    lifecycle_status_name TEXT NOT NULL UNIQUE
);
INSERT INTO lifecycle_status VALUES('00000000-0000-4000-8000-000000000001','draft');
INSERT INTO lifecycle_status VALUES('00000000-0000-4000-8000-000000000002','published');
INSERT INTO lifecycle_status VALUES('00000000-0000-4000-8000-000000000003','deprecation');
CREATE TABLE knowledge_based_system (
    id TEXT PRIMARY KEY,
    knowledge_based_system_name TEXT NOT NULL,
    type TEXT NOT NULL,
    supported_language TEXT NOT NULL,
    lifecycle_status_id TEXT NOT NULL REFERENCES lifecycle_status(id)
, description TEXT NOT NULL DEFAULT '', long_description TEXT NOT NULL DEFAULT '');
INSERT INTO knowledge_based_system VALUES('49f7441d-5537-4244-a201-96b6c5b99920','Glossary terms','terms-list','en','00000000-0000-4000-8000-000000000001','Terms read out of /tmp/glossary.md.','');
CREATE TABLE term (
    id TEXT PRIMARY KEY,
    system_id TEXT NOT NULL REFERENCES knowledge_based_system(id) ON DELETE CASCADE,
    word TEXT NOT NULL,
    definition TEXT NOT NULL,
    lifecycle_status_id TEXT NOT NULL REFERENCES lifecycle_status(id),
    UNIQUE (system_id, word)
);
INSERT INTO term VALUES('d86b9110-4d59-49c2-8c91-8c77cb485c6a','49f7441d-5537-4244-a201-96b6c5b99920','Car','A road vehicle with four wheels that carries people.','00000000-0000-4000-8000-000000000001');
INSERT INTO term VALUES('1c3a7b50-7377-468d-ae41-02ed8149ced6','49f7441d-5537-4244-a201-96b6c5b99920','Tire','The rubber covering on a wheel that meets the road.','00000000-0000-4000-8000-000000000001');
CREATE TABLE version (
    id TEXT PRIMARY KEY,
    object_id TEXT NOT NULL,
    object_type TEXT NOT NULL,
    version_number INTEGER NOT NULL,
    changed_at TEXT NOT NULL,
    state_json TEXT NOT NULL,
    user_id TEXT,
    UNIQUE (object_id, version_number)
);
INSERT INTO version VALUES('367a34d1-1574-4575-adf9-8971fcc0c850','49f7441d-5537-4244-a201-96b6c5b99920','knowledge-based-system',1,'2026-10-05T02:47:02.786140+00:00','{"id":"49f7441d-5537-4244-a201-96b6c5b99920","knowledge_based_system_name":"Glossary terms","description":"Terms read out of /tmp/glossary.md.","long_description":"","type":"terms-list","supported_language":"en","lifecycle_status_id":"00000000-0000-4000-8000-000000000001"}','Terry MacGregor');
INSERT INTO version VALUES('15f622e2-8dfe-427e-bfcc-a37e5b8998a2','d86b9110-4d59-49c2-8c91-8c77cb485c6a','term',1,'2026-10-05T02:47:02.786719+00:00','{"id":"d86b9110-4d59-49c2-8c91-8c77cb485c6a","system_id":"49f7441d-5537-4244-a201-96b6c5b99920","word":"Car","definition":"A road vehicle with four wheels that carries people.","lifecycle_status_id":"00000000-0000-4000-8000-000000000001"}','Terry MacGregor');
INSERT INTO version VALUES('72a8eb39-537b-438c-b039-fb6d6c73107d','1c3a7b50-7377-468d-ae41-02ed8149ced6','term',1,'2026-10-05T02:47:02.787483+00:00','{"id":"1c3a7b50-7377-468d-ae41-02ed8149ced6","system_id":"49f7441d-5537-4244-a201-96b6c5b99920","word":"Tire","definition":"The rubber covering on a wheel that meets the road.","lifecycle_status_id":"00000000-0000-4000-8000-000000000001"}','Terry MacGregor');
CREATE TABLE setting (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
COMMIT;
