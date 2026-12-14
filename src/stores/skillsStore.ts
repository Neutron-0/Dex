import { create } from 'zustand';
import { safeInvoke } from '../services/tauriBridge';
import type { SkillDefinition, SkillExecutionResult } from '../types/skills';

interface SkillsStoreState {
  skills: SkillDefinition[];
  loading: boolean;
  error: string | null;
  activeRunningId: string | null;
  lastResult: SkillExecutionResult | null;
  selectedSkillCode: string | null;
  /** Id of the skill the currently loaded code belongs to. */
  selectedSkillId: string | null;

  // Actions
  fetchSkills: () => Promise<void>;
  executeSkill: (id: string, extraArgs?: string) => Promise<SkillExecutionResult>;
  readSkillCode: (id: string) => Promise<string>;
  learnNewSkill: (
    name: string,
    description: string,
    triggers: string[],
    scriptCode: string
  ) => Promise<SkillDefinition>;
  selfEngineerSkill: (intent: string, instruction: string) => Promise<SkillDefinition>;
  clearLastResult: () => void;
}

// Monotonic fetch sequence: stale list responses must not overwrite newer.
let fetchSkillsSeq = 0;

export const useSkillsStore = create<SkillsStoreState>((set, get) => ({
  skills: [],
  loading: false,
  error: null,
  activeRunningId: null,
  lastResult: null,
  selectedSkillCode: null,
  selectedSkillId: null,

  fetchSkills: async () => {
    const mySeq = ++fetchSkillsSeq;
    try {
      set({ loading: true, error: null });
      const list = await safeInvoke<SkillDefinition[]>('list_skills');
      if (mySeq !== fetchSkillsSeq) return;
      set({ skills: list || [], loading: false });
    } catch (err: unknown) {
      if (mySeq !== fetchSkillsSeq) return;
      set({ error: String(err), loading: false });
    }
  },

  executeSkill: async (id: string, extraArgs?: string) => {
    // Single-flight: two concurrent runs corrupted the running indicator
    // (the first finisher cleared the second's state and result).
    if (get().activeRunningId) {
      throw new Error(`Skill '${get().activeRunningId}' is still running`);
    }
    try {
      set({ activeRunningId: id, error: null });
      const res = await safeInvoke<SkillExecutionResult>('execute_skill', {
        skillId: id,
        extraArgs: extraArgs || null,
      });
      set({ activeRunningId: null, lastResult: res });
      // Refresh skills to update counts and timestamps
      void get().fetchSkills();
      return res;
    } catch (err: unknown) {
      set({ activeRunningId: null, error: String(err) });
      throw err;
    }
  },

  readSkillCode: async (id: string) => {
    try {
      // Clear first: the drawer must never show the previous skill's code
      // under the newly selected skill's name.
      set({ selectedSkillCode: null, selectedSkillId: id, error: null });
      const code = await safeInvoke<string>('read_skill_code', { skillId: id });
      // Ignore a response for a skill the user already navigated away from.
      if (get().selectedSkillId !== id) return code;
      set({ selectedSkillCode: code });
      return code;
    } catch (err: unknown) {
      set({ error: String(err) });
      throw err;
    }
  },

  learnNewSkill: async (name, description, triggers, scriptCode) => {
    try {
      set({ loading: true, error: null });
      const learned = await safeInvoke<SkillDefinition>('learn_new_skill', {
        name,
        description,
        triggers,
        scriptCode,
      });
      await get().fetchSkills();
      set({ loading: false });
      return learned;
    } catch (err: unknown) {
      set({ error: String(err), loading: false });
      throw err;
    }
  },

  selfEngineerSkill: async (intent, instruction) => {
    try {
      set({ loading: true, error: null });
      const learned = await safeInvoke<SkillDefinition>('self_engineer_skill', {
        intent,
        instruction,
      });
      await get().fetchSkills();
      set({ loading: false });
      return learned;
    } catch (err: unknown) {
      set({ error: String(err), loading: false });
      throw err;
    }
  },

  clearLastResult: () => set({ lastResult: null, selectedSkillCode: null, selectedSkillId: null }),
}));
