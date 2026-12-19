// SPDX-License-Identifier: Apache-2.0
import {array,fields,requireThat,indexBy,ordered,distinct,one,label,pairs,integer} from './core.mjs'

// null means not established. Unrecognised keys fail instead of disappearing.
const domains={
  measure:['risk','risk difference','risk ratio','rate','rate ratio','hazard ratio','odds ratio',
    'generalised odds ratio','mean difference','geometric mean ratio','win ratio','restricted mean time difference'],
  counting:['first','recurrent','fixed-time','hierarchical','continuous'],
  death:['component','terminal','competing','censored','while alive','unrelated'],
  strategy:['assignment','on treatment','hypothetical','composite','principal stratum','mixed'],
  analysis:['randomised','modified','treated','historical','observational','completers','per protocol'],
  role:['primary','secondary','exploratory','follow-up','sensitivity','unspecified']
}
const keys=['population','intervention','control','components','counting','measure','origin','horizon',
  'death','strategy','analysis','role']
const directions={
  population:'Restrict to common eligibility and assess transportability.',
  intervention:'Match treatment timing, intensity and co-interventions.',
  control:'Align comparator treatment and background care.',
  components:'Reconstruct the same component set from adjudicated events.',
  counting:'Obtain event sequences and specify first or recurrent events.',
  measure:'Estimate the same effect measure using an appropriate common model.',
  origin:'Choose a common time zero and address delayed entry.',
  horizon:'Re-estimate at a common supported follow-up time.',
  death:'Specify a common death or competing-event strategy.',
  strategy:'Handle discontinuation, rescue and crossover consistently.',
  analysis:'Reconstruct the same analysis population with exclusions documented.',
  role:'Distinguish primary from secondary and exploratory evidence.'
}
export function validateProfile(x){
  fields(x,['id','source','locator',...keys],['groups','note'])
  for(const k of ['id','source','locator'])label(x[k],k)
  if(x.groups!=null)distinct(array(x.groups,'evidence groups',1).map(g=>label(g,'group')),'group')
  if(x.note!=null)label(x.note,'note')
  for(const k of keys){
    if(x[k]===null)continue
    if(k==='components')distinct(array(x[k],'components',1).map(c=>label(c,'component')),'component')
    else if(Object.hasOwn(domains,k))one(x[k],domains[k],k)
    else label(x[k],k)
  }
  if(x.death==='component'&&x.components!==null)
    requireThat(x.components.some(c=>/(^|\s)(death|mortality)$/i.test(c)),'Death absent from declared composite')
  if(x.counting==='recurrent')requireThat(!['risk','risk ratio','risk difference'].includes(x.measure),'Cannot read recurrent events as participant risk')
  return x
}
function axis(x,k){return k==='components'&&x[k]!==null?ordered(x[k]):x[k]}
export function compare(left,right){
  validateProfile(left);validateProfile(right)
  requireThat(left.id!==right.id,'Same estimate')
  const shared=(left.groups??[]).filter(g=>right.groups?.includes(g))
  const dependency=shared.length?'linked':(!left.groups||!right.groups)?'unknown':'no mapped overlap'
  const axes=keys.map(k=>{
    const a=axis(left,k),b=axis(right,k)
    const status=a===null||b===null?'unknown':JSON.stringify(a)===JSON.stringify(b)?'aligned':'different'
    return {axis:k,status,left:a,right:b,action:status==='aligned'?null:directions[k]}
  })
  const differences=axes.filter(a=>a.status==='different').map(a=>a.axis)
  const missing=axes.filter(a=>a.status==='unknown').map(a=>a.axis)
  const decision=shared.length?'dependent':differences.length?'reconstruct':
    missing.length||dependency==='unknown'?'resolve gaps':'eligible for assessment'
  return {left:left.id,right:right.id,decision,dependency,shared,differences,missing,axes}
}
export function matrix(profiles){
  const idx=indexBy(array(profiles,'profiles',2).map(validateProfile))
  const comparisons=pairs([...idx.keys()]).map(([a,b])=>compare(idx.get(a),idx.get(b)))
  const counts=Object.fromEntries(keys.map(axis=>[axis,
    Object.fromEntries(['different','unknown','aligned'].map(status=>[status,comparisons.filter(c=>
      c.axes.some(x=>x.axis===axis&&x.status===status)).length]))]))
  return {counts,comparisons,note:'Alignment is necessary but cannot establish exchangeability or independence.'}
}

// What can be inferred about a binary risk difference when participant outcomes are missing?
export function riskBounds(x){
  fields(x,['assigned','known','events'])
  const {assigned:n,known:k,events:e}=x
  integer(n,'assigned',1);integer(k,'known');integer(e,'events')
  requireThat(e<=k&&k<=n,'Invalid observed counts')
  return {lower:e/n,upper:(e+(n-k))/n,completeCase:k?e/k:null,missing:n-k}
}
export function differenceBounds(treatment,control){
  const a=riskBounds(treatment),b=riskBounds(control)
  const lower=a.lower-b.upper,upper=a.upper-b.lower
  return {treatment:a,control:b,lower,upper,
    completeCase:a.completeCase===null||b.completeCase===null?null:a.completeCase-b.completeCase,
    direction:upper<0?'lower':lower>0?'higher':'undetermined',
    assumptions:'Binary participant outcome at one fixed horizon. Missing outcomes range independently from zero to one. No censoring adjustment or sampling uncertainty.'}
}
