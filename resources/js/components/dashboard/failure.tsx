import { RotateCw } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

export function Failure({ error, retry, className }: { error: string; retry: () => void; className?: string }) {
    return (
        <div role="alert" className={cn('grid justify-items-center gap-3 py-16 text-center text-sm', className)}>
            <p>{error}</p>
            <Button variant="outline" size="sm" onClick={retry}>
                <RotateCw /> Try again
            </Button>
        </div>
    );
}
