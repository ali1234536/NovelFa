-- Keep the original books table readable by beta 1. Also index changes it makes.
BEGIN IMMEDIATE;
CREATE TABLE IF NOT EXISTS catalog(id TEXT PRIMARY KEY, summary TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS trash(id TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS covers(id TEXT PRIMARY KEY, data BLOB NOT NULL);
CREATE TRIGGER IF NOT EXISTS index_book AFTER INSERT ON books BEGIN
  INSERT OR REPLACE INTO catalog VALUES (NEW.id,json_set(json_remove(NEW.info,'$.chapters'),'$.count',json_array_length(NEW.info,'$.chapters')));
END;
CREATE TRIGGER IF NOT EXISTS update_book AFTER UPDATE OF info ON books BEGIN
  UPDATE catalog SET summary=json_set(json_remove(NEW.info,'$.chapters'),'$.count',json_array_length(NEW.info,'$.chapters')) WHERE id=NEW.id;
END;
CREATE TRIGGER IF NOT EXISTS forget_book AFTER DELETE ON books BEGIN
  DELETE FROM catalog WHERE id=OLD.id;
  DELETE FROM covers WHERE id=OLD.id;
  DELETE FROM trash WHERE id=OLD.id;
END;
INSERT OR IGNORE INTO catalog
  SELECT id,json_set(json_remove(info,'$.chapters'),'$.count',json_array_length(info,'$.chapters')) FROM books;
PRAGMA user_version=2;
COMMIT;
