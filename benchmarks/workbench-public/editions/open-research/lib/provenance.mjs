// SPDX-License-Identifier: Apache-2.0
import {label,requireThat,ordered,sha,indexBy,fields,one,day} from './core.mjs'
import {readFileSync} from 'node:fs'

export const baseDigest='b73986be11c2fc897375a386c06995cf73b2e98bc01766a45ccccf906eb1c8b2'
export function baseline(file=new URL('../data/previous.json',import.meta.url)){
  const bytes=readFileSync(file)
  requireThat(sha(bytes)===baseDigest,'Previous edition changed')
  return JSON.parse(bytes)
}
export function publicURL(s) {
  const u=new URL(label(s,'source URL'))
  requireThat(u.protocol==='https:'&&!u.username&&!u.password&&!u.port&&!/\s/.test(s),'Expected uncredentialled HTTPS reference')
  return u
}
// Identify a document separately from the place within it. Keep decision IDs and versions.
export function identity(url){
  const u=publicURL(url)
  u.hash=''
  const {hostname:h,pathname:p}=u
  const pmid=h==='pubmed.ncbi.nlm.nih.gov'&&p.match(/^\/([1-9]\d*)\/?$/)
  if(pmid)return 'pmid:'+pmid[1]
  const pmc=h==='pmc.ncbi.nlm.nih.gov'&&p.match(/^\/articles\/(PMC\d+)\/?$/)
  if(pmc)return 'pmc:'+pmc[1]
  for(const k of [...u.searchParams.keys()])if(/^utm_/i.test(k))u.searchParams.delete(k)
  u.searchParams.sort()
  if(h==='doi.org'&&/^\/10\.\d+\/.+/.test(p)&&!u.search)return 'doi:'+p.slice(1).toLowerCase()
  if(h==='clinicaltrials.gov'&&/^\/study\/NCT\d{8}\/?$/.test(p)&&!u.search)return 'trial:'+p.split('/')[2]
  return 'url:'+u.href
}

export function registry(rows=baseline()){
  const idx=indexBy(rows), byRef=new Map(),byFamily=new Map()
  const add=(m,k,v)=>{if(!m.has(k))m.set(k,new Set());m.get(k).add(v)}
  for(const r of rows){
    requireThat(idx.has(r.family),'Unknown family '+r.family)
    add(byFamily,r.family,r.id)
    for(const url of r.links)add(byRef,identity(url),r.id)
    for(const e of r.related){
      const target=idx.get(e.related)
      requireThat(target,'Missing neighbour '+e.related)
      if(e.binds)requireThat(target.family===r.family,'Broken dependency '+r.id)
    }
  }
  function lookup(url){
    const key=identity(url)
    const ids=ordered(byRef.get(key)??[])
    return {key,ids,families:ordered(ids.map(id=>idx.get(id).family))}
  }
  return {rows:idx,byRef,byFamily,lookup}
}
export const kinds=['trial','follow-up','registry','regulator','protocol','analysis','review','historical cohort']
export function sources(rows){
  const idx=indexBy(rows,'sources')
  for(const s of rows){
    fields(s,['id','url','locator','kind'],['issued','accessed','note','scope'])
    label(s.locator,'locator')
    identity(s.url)
    one(s.kind,kinds,'source type')
    if(s.issued!=null) day(s.issued)
    if(s.accessed!=null) day(s.accessed)
    if(s.issued&&s.accessed) requireThat(s.issued<=s.accessed,'Edition after access')
    for(const k of ['note','scope'])if(k in s)label(s[k],k)
  }
  return idx
}
export function compareSources(rows,reg=registry()){
  const idx=sources(rows),groups=new Map()
  for(const s of idx.values()){
    const {key,ids,families}=reg.lookup(s.url)
    if(!groups.has(key))groups.set(key,{key,ids,families,locators:[]})
    groups.get(key).locators.push(s.id)
  }
  return [...groups.values()].map(g=>({...g,priorDocument:Boolean(g.ids.length)}))
}
