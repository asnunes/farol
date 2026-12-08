import { expect, it, vi } from "vitest";
import { excerpt } from "./excerpt";
import { splitRows } from "./diff/split";
import type { FileDiff } from "@/api";

it("reconstructs an old range across two hunks and a shifted unchanged gap", async () => {
  const load = vi.fn(async (_path: string, from: number, to: number) => Array.from({length: to - from + 1}, (_, i) => `line ${from+i}\r`));
  const result = await excerpt(diff, {kind:"lines",path:"a.rs",side:"old",from:2,to:8}, load);
  const lines = result.hunks.flatMap(h => h.lines);
  expect(lines.filter(l => l.oldNumber !== null).map(l => l.oldNumber)).toEqual([2,3,4,5,6,7,8]);
  expect(lines.find(l => l.oldNumber === 4)).toMatchObject({newNumber:5,content:"line 5"});
  expect(lines.some(l => l.kind === "added")).toBe(true);
  expect(lines.some(l => l.kind === "removed")).toBe(true);
  expect(lines.every(l => !l.content.endsWith("\r"))).toBe(true);
  expect(splitRows(lines)[0]).toEqual({left:0,right:1});
  expect(splitRows(lines)[1]).toEqual({left:null,right:2});
  expect(load).toHaveBeenCalledWith("a.rs",5,7);
});

it("keeps old replacement rows when a new-side excerpt cites their additions", async () => {
  const result = await excerpt(diff, {kind:"lines",path:"a.rs",side:"new",from:2,to:3}, async () => []);
  expect(result.hunks.flatMap(h => h.lines).map(l => l.kind)).toEqual(["removed","added","added"]);
});

const diff: FileDiff = {
  path:"a.rs",status:"modified",binary:false,additions:3,deletions:2,lineCount:10,
  hunks:[
    {oldStart:2,oldLines:2,newStart:2,newLines:3,lines:[
      {kind:"removed",oldNumber:2,newNumber:null,content:"before\r"},
      {kind:"added",oldNumber:null,newNumber:2,content:"after\r"},
      {kind:"added",oldNumber:null,newNumber:3,content:"extra\r"},
      {kind:"context",oldNumber:3,newNumber:4,content:"same\r"},
    ]},
    {oldStart:7,oldLines:2,newStart:8,newLines:2,lines:[
      {kind:"context",oldNumber:7,newNumber:8,content:"same"},
      {kind:"removed",oldNumber:8,newNumber:null,content:"old"},
      {kind:"added",oldNumber:null,newNumber:9,content:"new"},
    ]},
  ],
};
