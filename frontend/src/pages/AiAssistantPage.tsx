import React, { useState } from 'react';
import { useMutation, useQuery } from '@tanstack/react-query';
import { Sparkles, Send, ShieldCheck, Wrench, Loader2, Bot, User } from 'lucide-react';
import { api } from '../lib/api';
import type { AiChatResponse, AiStatusResponse } from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { StatusBadge } from '../components/ui/StatusBadge';

interface ChatMessage {
  id: string;
  role: 'user' | 'assistant';
  content: string;
  mode?: 'llm' | 'rule-based';
  provider?: string;
  toolsUsed?: string[];
}

const suggestedPrompts = [
  'Which products are low on stock?',
  'Which store has the most inventory?',
  'Which products need replenishment?',
  'What are the pending purchase orders?',
  'What is the current inventory valuation?',
];

export const AiAssistantPage: React.FC = () => {
  const [input, setInput] = useState('');
  const [messages, setMessages] = useState<ChatMessage[]>([
    {
      id: 'welcome',
      role: 'assistant',
      content:
        'Hello! I am StockSense AI. Ask me about low-stock products, store rankings, pending replenishment suggestions, open purchase orders, or total inventory valuation. Every answer uses validated, role-scoped read-only database tools.',
    },
  ]);

  const { data: status } = useQuery({
    queryKey: ['ai-status'],
    queryFn: () => api.get<AiStatusResponse>('/api/ai/status'),
  });

  const chatMutation = useMutation({
    mutationFn: (message: string) => api.post<AiChatResponse>('/api/ai/chat', { message }),
    onSuccess: (res) => {
      setMessages((prev) => [
        ...prev,
        {
          id: `ai-${Date.now()}`,
          role: 'assistant',
          content: res.answer,
          mode: res.mode,
          provider: res.provider,
          toolsUsed: res.tools_used,
        },
      ]);
    },
    onError: (err) => {
      setMessages((prev) => [
        ...prev,
        {
          id: `err-${Date.now()}`,
          role: 'assistant',
          content: `Error: ${err instanceof Error ? err.message : 'Unable to process request.'}`,
        },
      ]);
    },
  });

  const sendMessage = (text: string) => {
    const trimmed = text.trim();
    if (!trimmed || chatMutation.isPending) return;
    setMessages((prev) => [...prev, { id: `u-${Date.now()}`, role: 'user', content: trimmed }]);
    setInput('');
    chatMutation.mutate(trimmed);
  };

  return (
    <div className="flex h-[calc(100vh-8.5rem)] flex-col">
      <PageHeader
        title="AI Inventory Assistant"
        description="Safe, read-only natural language queries scoped to your store permissions."
        actions={
          status && (
            <StatusBadge
              status={status.mode === 'llm' ? 'LLM ACTIVE' : 'RULE-BASED FALLBACK'}
              tone={status.mode === 'llm' ? 'emerald' : 'indigo'}
            />
          )
        }
      />

      {/* Security & Engine Info Bar */}
      <div className="mb-4 flex flex-wrap items-center justify-between gap-2 rounded-xl border border-slate-200/80 bg-white px-4 py-2.5 text-xs text-slate-600 shadow-xs">
        <div className="flex items-center gap-2">
          <ShieldCheck className="h-4 w-4 text-emerald-600" />
          <span>
            No arbitrary SQL allowed · Parameterized read-only tools · RBAC enforced on backend
          </span>
        </div>
        {status && (
          <span className="font-medium text-slate-700">
            Engine: {status.provider}
            {status.model ? ` (${status.model})` : ''}
          </span>
        )}
      </div>

      {/* Chat Container */}
      <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border border-slate-200/80 bg-white shadow-xs">
        <div className="flex-1 space-y-4 overflow-y-auto p-5">
          {messages.map((msg) => (
            <div
              key={msg.id}
              className={`flex gap-3 ${msg.role === 'user' ? 'justify-end' : 'justify-start'}`}
            >
              {msg.role === 'assistant' && (
                <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-[#0B1220] text-teal-400">
                  <Bot className="h-4 w-4" />
                </div>
              )}
              <div
                className={`max-w-2xl rounded-2xl px-4 py-3 text-sm leading-relaxed ${
                  msg.role === 'user'
                    ? 'bg-[#0B1220] text-white'
                    : 'border border-slate-200/80 bg-slate-50 text-slate-800'
                }`}
              >
                <div className="whitespace-pre-wrap">{msg.content}</div>
                {msg.toolsUsed && msg.toolsUsed.length > 0 && (
                  <div className="mt-2.5 flex flex-wrap items-center gap-1.5 border-t border-slate-200/70 pt-2 text-[11px] text-slate-500">
                    <Wrench className="h-3 w-3" />
                    <span>Tools:</span>
                    {msg.toolsUsed.map((tool) => (
                      <code
                        key={tool}
                        className="rounded bg-white px-1.5 py-0.5 text-[10px] font-medium text-slate-700 ring-1 ring-slate-200"
                      >
                        {tool}
                      </code>
                    ))}
                  </div>
                )}
              </div>
              {msg.role === 'user' && (
                <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-teal-100 text-teal-800">
                  <User className="h-4 w-4" />
                </div>
              )}
            </div>
          ))}
          {chatMutation.isPending && (
            <div className="flex items-center gap-2 text-xs text-slate-500">
              <Loader2 className="h-4 w-4 animate-spin text-teal-600" />
              Running validated inventory query tools...
            </div>
          )}
        </div>

        {/* Suggested Prompts + Input */}
        <div className="border-t border-slate-100 bg-slate-50/70 p-4">
          <div className="mb-3 flex flex-wrap gap-2">
            {suggestedPrompts.map((prompt) => (
              <button
                key={prompt}
                type="button"
                disabled={chatMutation.isPending}
                onClick={() => sendMessage(prompt)}
                className="inline-flex items-center gap-1.5 rounded-full border border-slate-200 bg-white px-3 py-1 text-xs font-medium text-slate-700 transition hover:border-teal-300 hover:bg-teal-50/50 hover:text-teal-800"
              >
                <Sparkles className="h-3 w-3 text-teal-500" />
                {prompt}
              </button>
            ))}
          </div>

          <form
            onSubmit={(e) => {
              e.preventDefault();
              sendMessage(input);
            }}
            className="flex gap-2"
          >
            <input
              type="text"
              value={input}
              onChange={(e) => setInput(e.target.value)}
              placeholder="Ask about stock levels, store rankings, replenishment, or purchase orders..."
              className="flex-1 rounded-xl border border-slate-300 bg-white px-4 py-2.5 text-sm outline-none focus:border-teal-500 focus:ring-2 focus:ring-teal-500/20"
            />
            <button
              type="submit"
              disabled={!input.trim() || chatMutation.isPending}
              className="inline-flex items-center gap-2 rounded-xl bg-[#0B1220] px-4 py-2.5 text-sm font-medium text-white transition hover:bg-slate-800 disabled:opacity-50"
            >
              <Send className="h-4 w-4" />
              Send
            </button>
          </form>
        </div>
      </div>
    </div>
  );
};
