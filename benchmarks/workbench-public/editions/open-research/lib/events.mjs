// SPDX-License-Identifier: Apache-2.0
// Teaching examples only. Count first events and recurrent observations side by side.
// CIF recursion: https://pmc.ncbi.nlm.nih.gov/articles/PMC2760993/ (nonparametric estimator).
import {array,fields,requireThat,integer,one} from './core.mjs'
function trajectory(x,horizon){
  fields(x,['n','visits','until','reason'])
  integer(x.n,'frequency',1);integer(x.until,'end of observation',1)
  one(x.reason,['death','withdrawn','administrative'],'end reason')
  array(x.visits,'admissions')
  let prev=0
  for(const v of x.visits){
    integer(v,'admission time',1)
    requireThat(prev<v&&v<=x.until,'Visits must increase and precede end of observation')
    requireThat(v!==x.until||x.reason!=='death','Specify temporal order within the day of death')
    prev=v
  }
  const exit=Math.min(horizon,x.until)
  const death=x.until<=horizon&&x.reason==='death'
  const visits=x.visits.filter(v=>v<=exit)
  const cause=visits.length?'admitted':death?'died':'censored'
  return {n:x.n,cause,time:visits[0]??exit,visits:visits.length,death,exit,
    incomplete:!death&&exit<horizon}
}

export function cumulative(riskTable){
  let risk=0,last=0
  for(const r of array(riskTable,'life table',1)){
    fields(r,['time','admitted','died','censored'])
    integer(r.time,'event day',1)
    requireThat(r.time>last,'Days must be unique and increasing')
    last=r.time
    for(const c of ['admitted','died','censored']) risk+=integer(r[c],c)
    requireThat(r.admitted+r.died+r.censored>0,'Empty time stratum')
  }
  const start=integer(risk,'baseline',1)
  let eventFree=1,admission=0,death=0,naive=1
  const curve=[]
  for(const r of riskTable){
    // Both cause increments use survival just before the event day.
    // End-of-day censoring follows the tied events.
    admission+=eventFree*(r.admitted/risk)
    death+=eventFree*(r.died/risk)
    eventFree*=1-(r.admitted+r.died)/risk
    naive*=1-r.admitted/risk
    curve.push({...r,atRisk:risk,eventFree,admission,death,naiveRisk:1-naive})
    risk-=r.admitted+r.died+r.censored
  }
  return {n:start,curve}
}
export function outcomes(input,horizon){
  fields(input,['type','trajectories'])
  one(input.type,['synthetic'],'input mode')
  integer(horizon,'horizon',1)
  const rows=array(input.trajectories,'trajectories',1).map(x=>trajectory(x,horizon))
  const grouped=new Map()
  for(const r of rows){
    if(!grouped.has(r.time))grouped.set(r.time,{time:r.time,admitted:0,died:0,censored:0})
    grouped.get(r.time)[r.cause]+=r.n
  }
  const {n,curve}=cumulative([...grouped.values()].sort((a,b)=>a.time-b.time))
  const sum=f=>integer(rows.reduce((s,r)=>s+r.n*Number(f(r)),0),'total')
  const admissions=sum(r=>r.visits),personDays=sum(r=>r.exit)
  const first=sum(r=>r.visits>0),terminal=sum(r=>r.cause==='died'),lostFirst=sum(r=>r.cause==='censored'&&r.incomplete)
  const last=curve.at(-1)
  const supported=last.time>=horizon||last.eventFree===0
  return {n,horizon,personDays,admissions,patientsAdmitted:first,
    repeatAdmissions:admissions-first,deaths:sum(r=>r.death),deathsBeforeAdmission:terminal,
    earlyExit:sum(r=>r.incomplete),unknownFirst:lostFirst,observedRatePer1000Days:1000*admissions/personDays,
    horizonSupported:supported,admissionIncidence:supported?last.admission:null,
    compositeRisk:supported?1-last.eventFree:null,naiveRiskIgnoringDeath:last.time>=horizon?last.naiveRisk:null,
    curve,assumptions:'Common day-zero entry. Independent observation censoring assumed for incidence. Death competes with first admission. Total admissions per observed time is descriptive.'}
}
