# Laravel Invoice Template Package

[![Latest Version on Packagist](https://img.shields.io/packagist/v/mikailfaruqali/invoice-template.svg?style=flat-square)](https://packagist.org/packages/mikailfaruqali/invoice-template)
[![Total Downloads](https://img.shields.io/packagist/dt/mikailfaruqali/invoice-template.svg?style=flat-square)](https://packagist.org/packages/mikailfaruqali/invoice-template)
[![License](https://img.shields.io/packagist/l/mikailfaruqali/invoice-template.svg?style=flat-square)](https://packagist.org/packages/mikailfaruqali/invoice-template)

A powerful Laravel package for generating professional PDF invoices with customizable templates. Features advanced header/footer support, multi-language capabilities, and a comprehensive template management system powered by a fast Rust engine that needs no browser.

## Features

### 🎨 **Template Management**
- **Database-driven templates** with full CRUD operations
- **Multi-language support** with locale-based template selection
- **Page-specific templates** using customizable slugs (invoice, receipt, summary, etc.)
- **Visual template editor** with live preview capabilities
- **Password-protected content editing** for security

### 📄 **PDF Generation**
- **Professional PDF output** from a single Rust program, with no Chrome or other software to install
- **Smart shrinking** that fits wide tables on the page while keeping the text as large as possible
- **Watermarks** stamped over every page with adjustable opacity
- **Page numbers** with `{PAGENO}` and `{TOPAGE}` in headers and footers
- **Customizable headers and footers** with Blade template support
- **Multiple paper sizes** (A4, A5, A3, Letter, Legal)
- **Portrait and landscape orientations**
- **Precise margin control** (top, bottom, left, right)
- **Header/footer spacing configuration**

### 🌐 **Internationalization**
- **Multi-language template support**
- **RTL/LTR text direction** handling
- **Locale-based template fallback** system
- **Session-based direction configuration**

### ⚙️ **Advanced Configuration**
- **Lossless images** and modern CSS (flexbox, grid, web fonts)
- **Custom font support** with font directory configuration
- **Flexible middleware** for route protection
- **Configurable table names** and route prefixes
- **Cross-platform engine** (Linux on amd64 and arm64, Windows on amd64, macOS on amd64 and arm64)

### 🔒 **Security**
- **Password protection** for template content modifications
- **Middleware-based access control**
- **Secure file generation** with unique filenames
- **CSRF protection** on all forms

## Installation

### Requirements

- PHP >= 7.4
- Laravel >= 5.0

### Step 1: Install the Package

```bash
composer require mikailfaruqali/invoice-template
```

### Step 2: Install the PDF Engine

Download the engine for your operating system and architecture:

```bash
php artisan invoice-template:install
```

It is one file that runs without anything else installed. It is saved to `storage/invoice-template/invoice-pdf` (`invoice-pdf.exe` on Windows). Use `--force` to reinstall it, or `--tag=` to install a specific release.

Without internet access, install it offline instead:

```bash
# from a release archive or binary copied to the server
php artisan invoice-template:install --path=/path/to/invoice-pdf_linux_amd64.tar.gz

# or build it from a clone of the repository (requires Rust 1.97+)
php artisan invoice-template:install --build
```

Then verify that the engine works:

```bash
php artisan invoice-template:check
```

JavaScript in templates does not run, so render charts and other dynamic content on the server, for example as inline SVG.

When you upgrade from a version that printed with Chrome, run `php artisan invoice-template:install --force` to replace the engine. The `chrome` config key is no longer used.

### Step 3: Publish Assets

```bash
php artisan vendor:publish --tag=snawbar-invoice-template-assets
```

This will publish:
- Configuration file: `config/snawbar-invoice-template.php`
- Migration file: `database/migrations/2025_08_20_000001_create_invoice_templates_table.php`

### Step 4: Run Migrations

```bash
php artisan migrate
```

### Step 5: Configure the Engine (optional)

The installed engine is used automatically. Override it in `config/snawbar-invoice-template.php` when needed:

```php
'binary' => NULL,                 // NULL uses storage/invoice-template/invoice-pdf
'timeout' => 300,
```

## Configuration

### Basic Configuration

```php
// config/snawbar-invoice-template.php

return [
    // Page slugs for template organization
    'page-slugs' => ['invoice', 'receipt', 'quotation', 'statement'],
    
    // Security password for content editing
    'password' => 'your-secure-password',
    
    // Route configuration
    'route-prefix' => 'invoice-templates',
    'middleware' => ['web', 'auth'],
    
    // Database table name
    'table' => 'invoice_templates',
    
    // PDF engine
    'binary' => NULL,
    'timeout' => 300,
];
```

## Usage

### Template Management Interface

Access the template management interface at:
```
/invoice-templates
```

The interface provides:
- Create, edit, and delete templates
- Live preview of template changes
- Multi-language template management
- Page slug organization
- Margin and spacing configuration

### Basic PDF Generation

```php
use Snawbar\InvoiceTemplate\InvoiceTemplate;

// Generate PDF for default template
$pdf = InvoiceTemplate::make()
    ->renderContent('your-invoice-view')
    ->contentData(['invoice' => $invoice])
    ->inline(); // Download immediately

// Save PDF to storage
$filePath = InvoiceTemplate::make()
    ->renderContent('your-invoice-view')
    ->contentData(['invoice' => $invoice])
    ->save();
```

### Page-Specific Templates

```php
// Use specific page template
$pdf = InvoiceTemplate::make('invoice')
    ->renderContent('invoices.template')
    ->contentData(['invoice' => $invoice])
    ->inline();

// Use receipt template
$pdf = InvoiceTemplate::make('receipt')
    ->renderContent('receipts.template')
    ->contentData(['receipt' => $receipt])
    ->inline();
```

### Advanced Usage with Headers and Footers

```php
$pdf = InvoiceTemplate::make('invoice')
    ->renderContent('invoices.content')
    ->contentData(['invoice' => $invoice])
    ->renderHeader('invoices.header')
    ->headerData(['company' => $company])
    ->renderFooter('invoices.footer')
    ->footerData(['terms' => $terms])
    ->renderPageNumber('invoices.page-number')
    ->renderWatermark('invoices.watermark')
    ->inline();
```

`renderPageNumber()` / `pageNumberData()` and `renderWatermark()` / `watermarkData()` work like the header and footer: the template's own **Page Number** or **Watermark Content** field wins when it is filled, otherwise the view is used, and the **Disable Page Number** / **Disable Watermark** switches still turn them off. The watermark view receives the content data merged with `watermarkData()`.

### Custom PDF Options

```php
$pdf = InvoiceTemplate::make()
    ->renderContent('your-view')
    ->setOptions([
        'page-size' => 'A4',
        'orientation' => 'portrait',
        'margin-top' => 50,
        'margin-bottom' => 30,
        'zoom' => 0.9,
    ])
    ->inline();
```

Supported options: `page-size`, `page-width`, `page-height`, `orientation`, `margin-top`, `margin-bottom`, `margin-left`, `margin-right`, `header-spacing`, `footer-spacing`, `disable-smart-shrinking`, `zoom`, `watermark-opacity`, `header-first-page-only`, `footer-last-page-only`, `page-number-height` (default `8` mm) and `copies`. The template's own settings take priority over these.

### Smart Shrinking

Content that is wider than the page is made to fit in the gentlest way that works:

1. Content that fits is printed as it is.
2. Content that is slightly too wide is scaled down, to 90% at the least.
3. Wider tables are tightened first: headings wrap and cells get less padding. Then the page is scaled by what is still missing.
4. When only a few lines are left for a last page, the document is scaled by up to 9% to save that page.

Turn it off for a template with the **Disable Smart Shrinking** switch, or with the `disable-smart-shrinking` option.

### Shared CSS Files

Share one stylesheet between the content, header, footer and watermark instead of repeating `<style>` and `@font-face` in every template:

```php
$pdf = InvoiceTemplate::make('invoice')
    ->renderContent('invoices.content')
    ->contentData(['invoice' => $invoice])
    ->cssFile(public_path('assets/css/print/invoice.css'))
    ->inline();

// several files at once
InvoiceTemplate::make()->cssFiles([
    public_path('assets/css/print/base.css'),
    public_path('assets/css/print/invoice.css'),
]);
```

The files are added at the top of each part's `<head>`, so a template's own styles still override them. Relative `url()` paths inside a CSS file (fonts, images) are resolved from the file's own folder.

### CSS Variables

Set CSS custom properties at runtime, for example a per-company brand color, and use them with `var()` in templates or shared CSS:

```php
InvoiceTemplate::make('invoice')
    ->renderContent('invoices.content')
    ->cssVariables([
        'brand' => $company->color,
        '--table-border' => '#dbdfea',
    ])
    ->cssVariable('font-size', '13px')
    ->inline();
```

```blade
<h1 style="color: var(--brand)">{{ $company->name }}</h1>
```

Names work with or without the leading `--`. The values apply to the content, header, footer and watermark, and override any `:root` defaults the templates define. Passing `null` or an empty value removes a variable.

### Page Numbers

Each template has a **Page Number** template, separate from the footer, that is drawn at the very bottom of **every** page, even when the footer is set to the last page only:

```blade
<div style="text-align: center; font-size: 11px">{PAGENO} / {TOPAGE}</div>
```

It has its own space below `margin_bottom` (the **Page Number** spacing field, `page_number_space`, 8 mm by default), so the footer keeps its full height and is drawn right above it. Turn it off with **Disable Page Number** (`disable_page_number` column).

### Copies per A4 Sheet

For small documents such as weight-scale tickets or A5 invoices, place several copies of each page on one A4 sheet, with dashed cut lines between them:

```php
InvoiceTemplate::make('weight-scale')
    ->renderContent('prints.weight-scale')
    ->contentData(['ticket' => $ticket])
    ->copies(4)
    ->inline();

InvoiceTemplate::raw('prints.weight-scale', $data, ['page_width' => 100, 'page_height' => 140, 'copies' => 4]);
```

| Page size | Copies that fit on A4 |
|-----------|-----------------------|
| A5 landscape (210 × 148 mm) | 2 |
| 100 × 140 mm | 4 |
| 80 × 120 mm | 4 |

The engine picks A4 portrait or landscape, whichever fits more, and never places more copies than fit.

This also works when the template itself is A4 (or any other size): if a single-page document only fills part of the page, each copy is trimmed to the height it really uses (header area + content + bottom margin) and the copies are stacked on that same paper. A half-page ticket on A4 prints twice on one sheet. If the content is too tall to fit twice, it prints normally.

### Watermarks

Each template has a **Watermark Content** field and an **Opacity** (0 – 1) in the template editor. The watermark is Blade HTML rendered with the content data and stamped over every page:

```blade
<div style="display:flex;align-items:center;justify-content:center;height:100vh">
    <div style="font-size:110px;color:#c00;transform:rotate(-35deg)">{{ $invoice->status }}</div>
</div>
```

Leave it empty for no watermark, or tick **Disable Watermark** (`disable_watermark` column) to turn it off while keeping its content.

### Working with Multiple Languages

```php
// Template selection priority:
// 1. Specific page + current locale
// 2. Specific page + wildcard locale (*)
// 3. Wildcard page (*) + current locale
// 4. Wildcard page (*) + wildcard locale (*)

// Set locale before generating
app()->setLocale('ar');

$pdf = InvoiceTemplate::make('invoice')
    ->renderContent('invoices.arabic')
    ->contentData(['invoice' => $invoice])
    ->inline();
```

### Programmatic Template Creation

```php
use Snawbar\InvoiceTemplate\InvoiceTemplate;

// Create default template
InvoiceTemplate::createDefault(['invoice'], [
    'header' => '<h1>{{ $company->name }}</h1>',
    'content' => '<div>Invoice content here</div>',
    'footer' => '<p>Thank you for your business</p>',
    'lang' => 'en',
    'paper_size' => 'A4',
    'orientation' => 'portrait'
]);
```

### Template Data Variables

Templates have access to default variables:

```blade
{{-- Available in all templates --}}
{{ $marginTop }}
{{ $marginRight }}
{{ $marginLeft }}
{{ $marginBottom }}
{{ $headerSpace }}
{{ $footerSpace }}
{{ $pageSize }}
{{ $orientation }}

{{-- Your custom data --}}
{{ $invoice->number }}
{{ $company->name }}
```

## Template Examples

### Invoice Header Template
```blade
<div style="text-align: center; padding: 20px;">
    <h1 style="margin: 0; color: #333;">{{ $company->name }}</h1>
    <p style="margin: 5px 0; color: #666;">{{ $company->address }}</p>
    <p style="margin: 5px 0; color: #666;">Phone: {{ $company->phone }} | Email: {{ $company->email }}</p>
</div>
```

### Invoice Content Template
```blade
<div style="padding: 20px;">
    <h2>Invoice #{{ $invoice->number }}</h2>
    
    <div style="margin: 20px 0;">
        <strong>Bill To:</strong><br>
        {{ $invoice->customer->name }}<br>
        {{ $invoice->customer->address }}
    </div>
    
    <table style="width: 100%; border-collapse: collapse; margin: 20px 0;">
        <thead>
            <tr style="background-color: #f5f5f5;">
                <th style="border: 1px solid #ddd; padding: 10px; text-align: left;">Item</th>
                <th style="border: 1px solid #ddd; padding: 10px; text-align: right;">Qty</th>
                <th style="border: 1px solid #ddd; padding: 10px; text-align: right;">Price</th>
                <th style="border: 1px solid #ddd; padding: 10px; text-align: right;">Total</th>
            </tr>
        </thead>
        <tbody>
            @foreach($invoice->items as $item)
            <tr>
                <td style="border: 1px solid #ddd; padding: 10px;">{{ $item->description }}</td>
                <td style="border: 1px solid #ddd; padding: 10px; text-align: right;">{{ $item->quantity }}</td>
                <td style="border: 1px solid #ddd; padding: 10px; text-align: right;">${{ number_format($item->price, 2) }}</td>
                <td style="border: 1px solid #ddd; padding: 10px; text-align: right;">${{ number_format($item->total, 2) }}</td>
            </tr>
            @endforeach
        </tbody>
        <tfoot>
            <tr style="background-color: #f5f5f5; font-weight: bold;">
                <td colspan="3" style="border: 1px solid #ddd; padding: 10px; text-align: right;">Total:</td>
                <td style="border: 1px solid #ddd; padding: 10px; text-align: right;">${{ number_format($invoice->total, 2) }}</td>
            </tr>
        </tfoot>
    </table>
</div>
```

### Invoice Footer Template
```blade
<div style="text-align: center; padding: 10px; font-size: 12px; color: #666;">
    <p>Thank you for your business!</p>
    <p>Questions? Contact us at {{ $company->email }} or {{ $company->phone }}</p>
    <p style="font-size: 10px;">Page {PAGENO} of {TOPAGE}</p>
</div>
```

## API Endpoints

The package provides RESTful API endpoints:

| Method | URI | Action | Description |
|--------|-----|--------|-------------|
| GET | `/invoice-templates` | index | Template management interface |
| GET | `/invoice-templates/get-data` | getData | Get all templates (JSON) |
| POST | `/invoice-templates/store` | store | Create new template |
| PUT | `/invoice-templates/update/{id}` | update | Update existing template |
| DELETE | `/invoice-templates/delete/{id}` | destroy | Delete template |

### API Usage Examples

```javascript
// Get all templates
fetch('/invoice-templates/get-data')
    .then(response => response.json())
    .then(templates => console.log(templates));

// Create new template
fetch('/invoice-templates/store', {
    method: 'POST',
    headers: {
        'Content-Type': 'application/json',
        'X-CSRF-TOKEN': document.querySelector('meta[name="csrf-token"]').content
    },
    body: JSON.stringify({
        page: ['invoice'],
        lang: 'en',
        header: '<h1>Header</h1>',
        content: '<div>Content</div>',
        footer: '<p>Footer</p>',
        paper_size: 'A4',
        orientation: 'portrait',
        password: 'your-password'
    })
});
```

## Database Schema

The package creates a `invoice_templates` table with the following structure:

```sql
CREATE TABLE `invoice_templates` (
  `id` bigint unsigned NOT NULL AUTO_INCREMENT,
  `page` json NOT NULL,                    -- Page slugs (JSON array)
  `header` longtext,                       -- Header template content
  `content` longtext,                      -- Main content template
  `footer` longtext,                       -- Footer template content
  `page_number` longtext,                  -- Page number template, drawn on every page
  `watermark` longtext,                    -- Watermark template content
  `watermark_opacity` double DEFAULT 0.3,  -- Watermark opacity (0 - 1)
  `logo` text,                            -- Logo path/URL
  `margin_top` double DEFAULT 0,          -- Top margin (mm)
  `margin_bottom` double DEFAULT 0,       -- Bottom margin (mm)
  `margin_left` double DEFAULT 0,         -- Left margin (mm)
  `margin_right` double DEFAULT 0,        -- Right margin (mm)
  `header_space` double DEFAULT 0,        -- Header spacing (mm)
  `footer_space` double DEFAULT 0,        -- Footer spacing (mm)
  `page_number_space` double DEFAULT 8,   -- Page number band height (mm)
  `orientation` enum('portrait','landscape') DEFAULT 'portrait',
  `paper_size` enum('A4','A5','A3','letter','legal') DEFAULT 'A4',
  `lang` varchar(255) DEFAULT 'en',       -- Language code
  `disabled_smart_shrinking` tinyint(1) DEFAULT 0,
  `disable_header` tinyint(1) DEFAULT 0,  -- Disable header rendering
  `disable_footer` tinyint(1) DEFAULT 0,  -- Disable footer rendering
  `disable_watermark` tinyint(1) DEFAULT 0, -- Disable watermark rendering
  `header_first_page_only` tinyint(1) DEFAULT 0, -- Draw the header on the first page only
  `footer_last_page_only` tinyint(1) DEFAULT 0,  -- Draw the footer on the last page only
  `disable_page_number` tinyint(1) DEFAULT 0,    -- Disable page number rendering
  `is_active` tinyint(1) DEFAULT 1,       -- Template active status
  PRIMARY KEY (`id`)
);
```

## Troubleshooting

### Common Issues

#### 1. PDF engine not found
```
PDF engine not found at [.../storage/invoice-template/invoice-pdf]
```
**Solution:** Run `php artisan invoice-template:install`, then `php artisan invoice-template:check`.

#### 2. Permission denied when saving PDFs
```
Error: Permission denied
```
**Solution:** Ensure the `public/files` directory is writable:
```bash
chmod -R 755 public/files
```

#### 3. Template not found
```
Error: No query results for model
```
**Solution:** Create a default template or ensure templates exist for your page slugs.

#### 4. CSRF token mismatch
```
Error: 419 Page Expired
```
**Solution:** Ensure CSRF token is included in AJAX requests:
```javascript
axios.defaults.headers.common['X-CSRF-TOKEN'] = 
    document.querySelector('meta[name="csrf-token"]').getAttribute('content');
```

### Performance Optimization

1. **Use template caching** for frequently used templates
2. **Optimize images** before including in templates
3. **Minimize CSS and HTML** in templates
4. **Reference local images and fonts by absolute path** (for example `public_path(...)`); the engine reads them without a web request

## Security Considerations

1. **Always validate input** when creating templates programmatically
2. **Use password protection** for content editing in production
3. **Sanitize user input** in template content
4. **Restrict access** using appropriate middleware
5. **Validate file paths** when working with logos and assets

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

### Development Setup

1. Clone the repository
2. Install dependencies: `composer install`
3. Run tests: `composer test`
4. Check code style: `composer pint`
5. Test the engine: `cargo test --release` in `engine/`

### Releasing the Engine

Run this on Windows, with your version in place of `5.0.0`. It needs Rust and Python, and downloads its other build tools the first time:

```powershell
.\engine\build-release.ps1 5.0.0
```

It builds the files for Linux, macOS and Windows and puts them in `dist/`. Then publish them as a GitHub release:

```powershell
gh release create 5.0.0 (Get-ChildItem dist).FullName --title 5.0.0 --generate-notes
```

`php artisan invoice-template:install` downloads the engine from the latest release. Keep the file names as they are, because the installer looks for them.

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Security

If you discover any security-related issues, please email alanfaruq85@gmail.com instead of using the issue tracker.

## Credits

- [Mikail Faruq Ali](https://github.com/mikailfaruqali)
- [All Contributors](../../contributors)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.

## Credits

The PDF engine is built on [Fagus](https://github.com/nforst/fagus) (MIT or Apache-2.0), an HTML and CSS to PDF engine written in Rust.

## Support

If you find this package helpful, please consider:
- ⭐ Starring the repository
- 🐛 Reporting bugs
- 💡 Suggesting new features
- 📖 Improving documentation

---

**Built with ❤️ for the Laravel community**