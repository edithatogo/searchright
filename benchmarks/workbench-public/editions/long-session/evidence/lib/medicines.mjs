// SPDX-License-Identifier: Apache-2.0
import {entries,day} from './types.mjs'
export function days(us,eu) {
  const a=day(us),b=day(eu)
  return a===null||b===null? null:(Date.parse(b)-Date.parse(a))/86400000
}
const schema=`
CREATE TABLE medicine (
  id TEXT PRIMARY KEY REFERENCES record(id), us TEXT NOT NULL COLLATE NOCASE UNIQUE,
  eu TEXT NOT NULL COLLATE NOCASE UNIQUE, substance TEXT NOT NULL,
  us_day TEXT, eu_day TEXT, conversion TEXT, population TEXT NOT NULL,
  original_status TEXT, later_event TEXT, date_note TEXT,
  reimbursement TEXT NOT NULL CHECK(reimbursement='unknown'),
  CHECK(conversion IS NULL OR (eu_day IS NOT NULL AND conversion>eu_day))
) STRICT;
CREATE VIEW timeline AS
SELECT *, cast(julianday(eu_day)-julianday(us_day) AS INTEGER) AS eu_minus_us_days,
          cast(julianday(conversion)-julianday(eu_day) AS INTEGER) AS to_conversion_days,
          CASE WHEN us_day IS NULL OR eu_day IS NULL THEN NULL
          WHEN eu_day=us_day THEN 'same day' WHEN eu_day<us_day THEN 'EU' ELSE 'US' END AS earlier
FROM medicine;`
export function medicines(db){
  db.exec(schema)
  const add=db.prepare('INSERT INTO medicine VALUES(?,?,?,?,?,?,?,?,?,?,?,?)')
  for(const [id,r] of entries(db,'products')){
    const text=r.condition_and_status
    const status=text.includes('EU conditional')?'EU conditional':null
    const later=text.match(/EU (?:withdrawn|suspended).*$/)?.[0]??null
    const note=text.match(/(?:EC decision|Effective on).*$/)?.[0]??null
    add.run(id,r.US_name,r.EU_name,r.substance,day(r.first_US),day(r.first_EU),null,
            text.split('. ')[0],status,later,note,'unknown')
  }
  for(const [id,r] of entries(db,'decisions')){
    add.run(id,r.brand,r.brand,r.substance,day(r.first_US),day(r.first_EU),day(r.EU_full_conversion),
      r.original_US_population,r.regulatory_status_at_first_decision,null,null,r.reimbursement)
  }
  for(const r of db.prepare('select * from timeline').all())
    if(days(r.us_day,r.eu_day)!==r.eu_minus_us_days)throw Error('Date difference '+r.id)
}
export function history(db,key){
  const rows=db.prepare('select * from timeline where us=? or eu=? or id=? or lower(substance)=lower(?)').all(key,key,key,key)
  if(!rows.length)throw Error('Unknown medicine '+key)
  return {rows,interpretation:'Signed calendar days from the original US decision to EU authorisation. Formulations and indications can differ. No inference about current availability, reimbursement, clinical value or time spent under review.'}
}
