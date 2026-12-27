<?php

namespace Snawbar\InvoiceTemplate\Console;

use Illuminate\Console\Command;
use Snawbar\InvoiceTemplate\InvoiceTemplate;
use Symfony\Component\Process\Process;

class CheckCommand extends Command
{
    protected $signature = 'invoice-template:check';

    protected $description = 'Verify that the PDF engine is installed and working';

    public function handle()
    {
        $binary = InvoiceTemplate::binaryPath();

        if (! is_file($binary)) {
            $this->components->error(sprintf('PDF engine not found at [%s]. Run "php artisan invoice-template:install".', $binary));

            return self::FAILURE;
        }

        $engine = $this->runEngine([$binary, '--version']);
        $render = $this->renderSample($binary);

        $this->components->twoColumnDetail('PDF engine', $engine['ok'] ? sprintf('%s <fg=gray>%s</>', $engine['output'], $binary) : sprintf('<fg=red>%s</>', $engine['output']));
        $this->components->twoColumnDetail('Test PDF', $render['ok'] ? 'rendered' : sprintf('<fg=red>%s</>', $render['output']));

        if ($engine['ok'] && $render['ok']) {
            $this->components->info('The PDF engine is ready.');

            return self::SUCCESS;
        }

        $this->components->error('One or more checks failed.');

        return self::FAILURE;
    }

    private function renderSample(string $binary): array
    {
        return $this->runEngine([$binary, '--content', '-', '--output', '-', '--quiet'], '<p>invoice-template</p>');
    }

    private function runEngine(array $command, ?string $input = NULL): array
    {
        $process = new Process($command, NULL, NULL, $input);
        $process->run();

        return [
            'ok' => $process->isSuccessful(),
            'output' => mb_trim($process->isSuccessful() ? $process->getOutput() : $process->getErrorOutput()),
        ];
    }
}
