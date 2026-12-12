import { describe, expect, it } from 'vitest'
import { importedOn, importWhen, roomProblem, surveyLine } from './importCopy'

describe('surveyLine', () => {
  it('says how many, how big and what is already there', () => {
    expect(surveyLine({ count: 10214, bytes: 48e9, already: 1180, free: null })).toBe('10,214 photos and videos · about 48 GB\n1,180 are already in your library and will be skipped.')
  })
  it('says one item plainly, with nothing it can’t tell', () => {
    expect(surveyLine({ count: 1, bytes: null, already: null, free: null })).toBe('1 photo or video')
  })
  it('says when everything is already there', () => {
    expect(surveyLine({ count: 3, bytes: 3e6, already: 3, free: null })).toBe('3 photos and videos · about 3 MB\nAll of them are already in your library.')
  })
})

describe('roomProblem', () => {
  it('says when the disk is too full', () => {
    expect(roomProblem({ count: 9, bytes: 50e9, already: 0, free: 20e9 })).toBe('This needs about 50 GB, and the disk has 20 GB free.')
  })
  it('counts only what is new', () => {
    expect(roomProblem({ count: 10, bytes: 50e9, already: 9, free: 20e9 })).toBeNull()
  })
  it('stays quiet when it can’t tell', () => {
    expect(roomProblem({ count: 9, bytes: 50e9, already: 0, free: null })).toBeNull()
    expect(roomProblem({ count: 9, bytes: null, already: 0, free: 1 })).toBeNull()
  })
})

describe('importWhen', () => {
  const now = new Date(2026, 11, 12, 15, 0)
  const at = (d: Date) => d.getTime() / 1000
  it('says today and yesterday', () => {
    expect(importWhen(at(new Date(2026, 11, 12, 9, 0)), now)).toBe('Today')
    expect(importWhen(at(new Date(2026, 11, 11, 23, 0)), now)).toBe('Yesterday')
  })
  it('gives the day this year, and the year before that', () => {
    expect(importWhen(at(new Date(2026, 10, 3)), now)).toBe('Nov 3')
    expect(importWhen(at(new Date(2025, 11, 12)), now)).toBe('Dec 12, 2025')
  })
})

describe('importedOn', () => {
  const now = new Date(2026, 11, 12, 15, 0)
  it('reads as a sentence', () => {
    expect(importedOn(new Date(2026, 11, 12, 9).getTime() / 1000, now)).toBe('Imported today')
    expect(importedOn(new Date(2026, 10, 3).getTime() / 1000, now)).toBe('Imported on Nov 3')
  })
})
