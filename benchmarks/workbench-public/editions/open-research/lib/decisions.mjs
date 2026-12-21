// SPDX-License-Identifier: Apache-2.0
import {requireThat,label,day,days,fields,one,indexBy,ordered,canonical,array} from './core.mjs'
import {publicURL} from './provenance.mjs'

// The unit of analysis is one legal scope and exact indication, not an ingredient.
const stateNames={
 grant:'authorised',expand:'authorised',convert:'authorised',restore:'authorised',
 suspend:'suspended',revoke:'revoked',withdraw:'withdrawn',expire:'expired'
}
const nonoperative=['recommend','opinion','announce','refer','refuse','application-withdrawn','coordination','review','communication']
const authorises=['grant','expand']
export function actionScope(s){
 fields(s,['jurisdiction','product','indication','authorityLevel'])
 one(s.jurisdiction,['EU','US','AU','GB'],'jurisdiction')
 for(const f of ['product','indication'])label(s[f],f)
 one(s.authorityLevel,['central','coordination','national','federal'],'authority level')
 if(s.jurisdiction==='EU')requireThat(s.authorityLevel!=='federal','Unsupported EU level')
 if(s.jurisdiction==='US')requireThat(s.authorityLevel==='federal','Specify a US federal scope')
 if(['GB','AU'].includes(s.jurisdiction))requireThat(s.authorityLevel==='national','Specify a national scope')
 return canonical(s)
}

const authorityDomains={
 US:['fda.gov','federalregister.gov','govinfo.gov'],
 EU:['ema.europa.eu','ec.europa.eu','health.ec.europa.eu','eur-lex.europa.eu'],
 GB:['gov.uk'],AU:['tga.gov.au','legislation.gov.au']
}
export function official(url,jurisdiction){
 const h=publicURL(url).hostname
 requireThat(authorityDomains[jurisdiction].some(d=>h===d||h.endsWith('.'+d)),'Unexpected authority host for '+jurisdiction)
 return true
}
export function validateAction(x){
 fields(x,['id','scope','type','date','effective','known','authority','url','locator'],['note','supersedes'])
 actionScope(x.scope)
 for(const f of ['id','authority','locator'])label(x[f],f)
 official(x.url,x.scope.jurisdiction)
 one(x.type,[...Object.keys(stateNames),...nonoperative],'regulatory action')
 day(x.date);day(x.known)
 requireThat(x.known>=x.date,'Evidence predates the recorded action')
 if(x.effective!==null){
   requireThat(Object.hasOwn(stateNames,x.type),'Advisory or application event cannot change authorisation')
   day(x.effective)
   requireThat(x.scope.authorityLevel!=='coordination','Coordination does not establish national implementation')
 }
 if(x.supersedes!==undefined)label(x.supersedes,'superseded ID')
 if(x.note!=null)label(x.note,'note')
 return x
}

export function actionRegister(events){
 const idx=indexBy(array(events,'events').map(validateAction),'events')
 const corrected=new Set()
 for(const x of idx.values()){
   if(!x.supersedes)continue
   const y=idx.get(x.supersedes)
   requireThat(y&&y.known<x.known,'A correction must reference an earlier known event')
   requireThat(actionScope(x.scope)===actionScope(y.scope),'Correction crosses product or indication')
   requireThat(!corrected.has(y.id),'Ambiguous supersession')
   requireThat(x.note,'Explain the correction')
   corrected.add(y.id)
 }
 return idx
}
function transition(state,action){
 if(state==='unobserved')return true
 if(authorises.includes(action))return ['withdrawn','expired','revoked'].includes(state)
 if(action==='restore')return state==='suspended'
 if(action==='suspend'||action==='convert')return state==='authorised'
 return ['authorised','suspended'].includes(state)
}
function byTime(a,b){
 return a.effective.localeCompare(b.effective)||a.id.localeCompare(b.id)
}

export function asOf(events,scope,on,known=on){
 day(on);day(known)
 const target=actionScope(scope)
 const idx=actionRegister(events)
 const visible=[...idx.values()].filter(x=>actionScope(x.scope)===target&&x.known<=known)
 const replaced=new Set(visible.map(x=>x.supersedes).filter(Boolean))
 const surviving=visible.filter(x=>!replaced.has(x.id))
 const effective=surviving.filter(x=>x.effective&&x.effective<=on).sort(byTime)
 const advisory=surviving.filter(x=>!Object.hasOwn(stateNames,x.type)&&x.date<=on)
 const pending=surviving.filter(x=>Object.hasOwn(stateNames,x.type)&&!x.effective&&x.date<=on)
 const future=surviving.filter(x=>x.effective&&x.effective>on)
 const history=[],issues=[]
 let state='unobserved',first=null,last=null
 for(const date of ordered(effective.map(x=>x.effective))){
   const matches=effective.filter(x=>x.effective===date)
   const types=ordered(matches.map(x=>x.type))
   const ids=matches.map(x=>x.id)
   const from=state
   if(types.length!==1){
     issues.push({date,ids,reason:'same-day ordering unresolved'})
     state='unresolved'
   }else{
     const type=types[0]
     if(state==='unobserved'&&!authorises.includes(type))issues.push({date,ids,reason:'earlier authorisation missing'})
     if(state==='unresolved'||!transition(state,type)){
       issues.push({date,ids,reason:'inconsistent transition'})
       state='unresolved'
     }else{
       state=stateNames[type]
       if(authorises.includes(type)&&!first)first=date
     }
   }
   history.push({date,ids,types,from,to:state})
   last=date
 }
 if(pending.length)issues.push({ids:pending.map(x=>x.id),reason:'operative date unknown'})
 const hasConflict=issues.some(x=>x.reason!=='earlier authorisation missing')
 return {scope,on,known,history,firstObservedGrant:first,latestEffective:last,
   observedState:state,conclusion:hasConflict?'unresolved':state,issues,
   advisory:advisory.map(x=>x.id),pending:pending.map(x=>x.id),future:future.map(x=>x.id),
   superseded:ordered(replaced),links:surviving.map(({id,url,locator})=>({id,url,locator})),
   note:'State follows only the listed effective events for this exact scope. Missing dates, national implementation, supply and status outside this record require separate evidence.'}
}
export function gap(x,y,match){
 fields(match,['product','indication','basis'])
 for(const key of ['product','indication','basis'])label(match[key],key)
 requireThat(x.scope.jurisdiction!==y.scope.jurisdiction,'Specify two jurisdictions')
 requireThat(x.scope.authorityLevel!=='coordination'&&y.scope.authorityLevel!=='coordination','No operative basis')
 requireThat(x.known===y.known&&x.on===y.on,'Time cuts differ')
 const a=x.firstObservedGrant,b=y.firstObservedGrant
 if(!a||!b||x.issues.length||y.issues.length)return null
 return {from:x.scope,to:y.scope,match,days:days(a,b),note:'Signed elapsed calendar days between first observed grants. No marketing or review-duration inference.'}
}
