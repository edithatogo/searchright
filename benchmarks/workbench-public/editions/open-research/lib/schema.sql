-- SPDX-License-Identifier: Apache-2.0
PRAGMA user_version=3;
CREATE TABLE sources(
  document TEXT PRIMARY KEY,
  url TEXT NOT NULL
) STRICT;
CREATE TABLE historical(
  id TEXT PRIMARY KEY, name TEXT NOT NULL, project TEXT NOT NULL,
  family TEXT NOT NULL, kind TEXT NOT NULL, pmid TEXT, reported INTEGER,
  basis TEXT, review TEXT, earlier_file TEXT NOT NULL,
  ordinal INTEGER NOT NULL, raw TEXT NOT NULL CHECK(json_valid(raw))
) STRICT;
CREATE TABLE historical_links(
  record TEXT REFERENCES historical(id) NOT NULL,
  document TEXT REFERENCES sources(document) NOT NULL,
  url TEXT NOT NULL,
  PRIMARY KEY(record,url)
) STRICT;
CREATE TABLE dependencies(
  src TEXT NOT NULL REFERENCES historical(id),
  dst TEXT NOT NULL REFERENCES historical(id),
  relation TEXT NOT NULL,
  basis TEXT NOT NULL,
  blocks INTEGER NOT NULL CHECK(blocks IN (0,1)),
  CHECK(src<>dst),
  PRIMARY KEY(src,dst,relation,basis)
) STRICT;
CREATE TABLE investigations(
  id TEXT PRIMARY KEY, project TEXT NOT NULL, title TEXT NOT NULL, decision TEXT NOT NULL,
  rival TEXT NOT NULL, falsification TEXT NOT NULL, digest TEXT NOT NULL CHECK(length(digest)=64)
) STRICT;
CREATE TABLE extracts(
  id TEXT PRIMARY KEY, investigation TEXT NOT NULL REFERENCES investigations(id),
  document TEXT NOT NULL REFERENCES sources(document), kind TEXT NOT NULL,
  url TEXT NOT NULL, locator TEXT NOT NULL, finding TEXT NOT NULL,
  UNIQUE(id,investigation)
) STRICT;
CREATE TABLE challenges(
  id TEXT PRIMARY KEY,
  investigation TEXT NOT NULL REFERENCES investigations(id),
  claim TEXT NOT NULL, reference_answer TEXT NOT NULL,
  rationale TEXT NOT NULL, skill TEXT NOT NULL,
  UNIQUE(id,investigation),
  CHECK(reference_answer IN ('supported','contradicted','undetermined'))
) STRICT;
CREATE TABLE evidence_options(
  challenge TEXT NOT NULL, investigation TEXT NOT NULL, option_id INTEGER NOT NULL CHECK(option_id>0),
  fact TEXT NOT NULL,
  PRIMARY KEY(challenge,option_id,fact),
  FOREIGN KEY(challenge,investigation) REFERENCES challenges(id,investigation),
  FOREIGN KEY(fact,investigation) REFERENCES extracts(id,investigation)
) STRICT;
CREATE TABLE prior_date_pairs(
  record TEXT PRIMARY KEY REFERENCES historical(id),
  us_day TEXT, eu_day TEXT, days INTEGER,
  low INTEGER, high INTEGER, note TEXT, classification TEXT NOT NULL,
  CHECK((days IS NULL)=(us_day IS NULL OR eu_day IS NULL)),
  CHECK(low<=high)
) STRICT;
CREATE TABLE examples(
  id TEXT PRIMARY KEY, kind TEXT NOT NULL,
  inputs TEXT NOT NULL CHECK(json_valid(inputs)),
  result TEXT NOT NULL CHECK(json_valid(result))
) STRICT;
CREATE TABLE meta(name TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
CREATE INDEX by_family ON historical(family);
CREATE INDEX by_pmid ON historical(pmid);
CREATE INDEX by_investigation ON extracts(investigation);
CREATE INDEX by_document ON extracts(document);
CREATE INDEX by_previous ON historical_links(document);
CREATE INDEX by_fact ON evidence_options(fact);
CREATE INDEX by_topic ON challenges(skill);
CREATE VIEW earlier_documents AS
 SELECT DISTINCT e.investigation,e.id fact,h.record,e.document
 FROM extracts e JOIN historical_links h USING(document);
CREATE VIEW evidence_chain AS
 SELECT c.id challenge,c.skill,c.claim,c.reference_answer,o.option_id,
        f.id fact,f.finding,f.url,f.locator
 FROM challenges c JOIN evidence_options o ON o.challenge=c.id
 JOIN extracts f ON f.id=o.fact;
CREATE VIEW review AS
 SELECT i.id,i.project,i.title,i.decision,i.rival,i.falsification,
        count(DISTINCT f.id) facts,count(DISTINCT f.document) documents,
        count(DISTINCT c.id) challenges
 FROM investigations i LEFT JOIN extracts f ON f.investigation=i.id
 LEFT JOIN challenges c ON c.investigation=i.id
 GROUP BY i.id;
CREATE VIEW reference_count AS
 SELECT document,count(DISTINCT study) AS records
 FROM (SELECT document,record study FROM historical_links
       UNION ALL SELECT document,investigation study FROM extracts)
 GROUP BY document;
CREATE VIEW linked_records AS
 SELECT src id,dst related,relation,basis,blocks FROM dependencies
 UNION ALL SELECT dst,src,relation,basis,blocks FROM dependencies;
CREATE VIEW searchable AS
 SELECT id,project,name title,'historical' type,raw body FROM historical
 UNION ALL SELECT id,project,title,'investigation',decision||' '||rival||' '||falsification FROM investigations
 UNION ALL SELECT f.id,i.project,i.title,'extract',f.locator||' '||f.finding||' '||f.url
 FROM extracts f JOIN investigations i ON i.id=f.investigation
 UNION ALL SELECT c.id,i.project,i.title,'challenge',c.claim||' '||c.rationale
 FROM challenges c JOIN investigations i ON i.id=c.investigation;
