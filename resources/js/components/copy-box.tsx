import { Check, Copy } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';

export function CopyBox({ text }: { text: string }) {
    const [copied, setCopied] = useState(false);

    async function copy() {
        await navigator.clipboard.writeText(text);
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    }

    return (
        <div className="bg-muted flex items-start gap-2 rounded-md border p-2 pl-3">
            <pre
                tabIndex={0}
                className="min-w-0 flex-1 overflow-x-auto py-1.5 max-sm:break-all max-sm:whitespace-pre-wrap font-mono text-xs leading-relaxed"
            >
                {text}
            </pre>
            <Button variant="ghost" size="sm" onClick={() => void copy()}>
                {copied ? <Check /> : <Copy />}
                <span aria-live="polite">{copied ? 'Copied' : 'Copy'}</span>
            </Button>
        </div>
    );
}
