// SPDX-License-Identifier: Apache-2.0
// Bounds conditional on a specified group of eligible index records.
// Do not reverse-engineer who was tested from separate aggregate claims.
function integer(x) {
  if (!Number.isSafeInteger(x)||x<0) throw Error('Expected nonnegative count')
  return x
}
export function partnerBounds({unit,eligible,linked,unlinked}) {
  if(unit!=='eligible index records')throw Error('Requires a defined eligible index cohort')
  if(eligible===null||linked===null)return {lower:null,upper:null,reason:'missing eligible or linked count'}
  if(!integer(eligible)||integer(linked)>eligible)throw Error('Invalid eligible denominator or linked count')
  const maxAdditional=unlinked===null?eligible-linked:Math.min(eligible-linked,integer(unlinked))
  return {lower:100*linked/eligible,upper:100*((linked+maxAdditional)/eligible),
          maxAdditional,reason:'Each unlinked record could account for at most one additional eligible index. No assumption that any belong to this cohort.'}
}
export function targetCount(group,pct){
  const b=partnerBounds(group)
  if(!Number.isInteger(pct)||pct<0||pct>100)throw Error('Choose an integer percentage from 0 to 100')
  if(b.lower===null)return {required:null,possible:null}
  const count=Number((BigInt(group.eligible)*BigInt(pct)+99n)/100n)
  const required=Math.max(0,count-group.linked)
  return {required,possible:required<=b.maxAdditional}
}
export function linkage(db,pct=50) {
  const row=db.prepare("select * from screening where site='Arjunan'").get()
  const found=row.caveat.match(/Linked sequential (\d+)\/(\d+)\. Upper scenario including (\d+) unlinked.*Reflex (\d+)\/(\d+)/)
  if(!found||row.cases!==null)throw Error('Check denominators in source')
  const [,linked,eligible,unlinked,reflex,total]=found.map(Number)
  const group={unit:'eligible index records',eligible,linked,unlinked}
  return {id:row.id,allIndividuals:row.denominator,sequential:group,percent:partnerBounds(group),
          targetPercent:pct,...targetCount(group,pct),
          reflex:{linked:reflex,eligible:total,observed:partnerBounds({...group,linked:reflex,eligible:total,unlinked:0}).lower},
          caveat:'Workflow-specific descriptive figures. No linked fraction can be inferred from unlinked service totals alone.'}
}
