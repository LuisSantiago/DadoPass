import {test} from 'node:test';
import assert from 'node:assert/strict';
import {
  MIN_PRELOAD_MS, STARTUP_TIMEOUT_MS, UPDATE_TIMEOUT_MS,
  preloadCopy, PRELOAD_KEY, readPreloadPreference, writePreloadPreference,
} from '../src/preloadContent.ts';

test('startup checks use the Dado Suite budget while manual checks can take longer',()=>{
  assert.equal(MIN_PRELOAD_MS,1500);
  assert.equal(STARTUP_TIMEOUT_MS,2000);
  assert.equal(UPDATE_TIMEOUT_MS,6500);
});

test('the startup checkbox defaults to enabled and persists a deliberate opt-out',()=>{
  const values=new Map<string,string>();
  const storage={
    getItem:(key:string)=>values.get(key)??null,
    setItem:(key:string,value:string)=>{values.set(key,value)},
  };
  assert.equal(readPreloadPreference(storage),true);
  writePreloadPreference(storage,false);
  assert.equal(values.get(PRELOAD_KEY),'false');
  assert.equal(readPreloadPreference(storage),false);
  writePreloadPreference(storage,true);
  assert.equal(readPreloadPreference(storage),true);
  assert.equal(readPreloadPreference({getItem(){throw Error('disabled')}}),true);
  assert.doesNotThrow(()=>writePreloadPreference({setItem(){throw Error('disabled')}},false));
});

test('every desktop language provides the three principles and three tips',()=>{
  for (const language of ['en','es','fr','de','it','pt']) {
    const copy=preloadCopy[language];
    for (const text of [copy.nonProfit,copy.noTelemetry,copy.free,copy.showAtStartup]) assert.ok(text);
    assert.equal(copy.tips.length,3);
  }
});
