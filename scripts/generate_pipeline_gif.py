#!/usr/bin/env python3
"""
Generate an animated GIF visualizing the step-by-step PDF digestion process
as implemented in the docling-pdf-cpp (and docling-pdf Rust/C++) project.
"""

import os
import math
from PIL import Image, ImageDraw, ImageFont

WIDTH = 1100
HEIGHT = 650

# Color Palette (Modern, sleek, dark-theme tech palette)
BG_COLOR = (15, 23, 42)          # Slate 900
PANEL_BG = (30, 41, 59)          # Slate 800
PANEL_BORDER = (51, 65, 85)      # Slate 700
TEXT_WHITE = (248, 250, 252)     # Slate 50
TEXT_MUTED = (148, 163, 184)     # Slate 400
TEXT_DIM = (100, 116, 139)       # Slate 500
ACCENT_BLUE = (56, 189, 248)     # Sky 400
ACCENT_CYAN = (45, 212, 191)     # Teal 400
ACCENT_GREEN = (74, 222, 128)    # Green 400
ACCENT_PURPLE = (192, 132, 252)  # Purple 400
ACCENT_AMBER = (251, 191, 36)    # Amber 400
ACCENT_ROSE = (251, 113, 133)    # Rose 400
ACCENT_INDIGO = (129, 140, 248)  # Indigo 400

# Try to find standard system font
def get_font(size, bold=False):
    font_paths = [
        "/System/Library/Fonts/SFPro-Bold.otf" if bold else "/System/Library/Fonts/SFPro-Regular.otf",
        "/System/Library/Fonts/HelveticaNeue.ttc",
        "/System/Library/Fonts/SFNSMono.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf" if bold else "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
    ]
    for p in font_paths:
        if os.path.exists(p):
            try:
                return ImageFont.truetype(p, size)
            except Exception:
                continue
    return ImageFont.load_default()

FONT_TITLE = get_font(22, bold=True)
FONT_SUBTITLE = get_font(14, bold=False)
FONT_STEP_TITLE = get_font(18, bold=True)
FONT_STEP_DESC = get_font(13, bold=False)
FONT_BADGE = get_font(11, bold=True)
FONT_CODE = get_font(12, bold=False)
FONT_CODE_BOLD = get_font(12, bold=True)
FONT_LABEL = get_font(10, bold=True)
FONT_DOC = get_font(11, bold=False)

STAGES = [
    {
        "id": "1",
        "title": "Stage 1: PDF Document Ingestion & Validation",
        "subtitle": "Native binary loading, header check (%PDF-), security sanitization & page indexing",
        "badge": "DOCLING-PDF NATIVE CORE",
        "badge_color": ACCENT_BLUE,
        "detail_title": "Raw PDF Stream Analysis",
        "details": [
            "• Validates magic bytes (%PDF-1.7) & cross-reference table (xref)",
            "• Maps page catalog dictionary and content streams",
            "• Parallel workers spawned for multi-page decompression",
            "• Dual engine parity: native C++20 and Rust (dpdf-core / dpdf-demo)",
        ],
        "step_num": 1,
        "active_box": "ingest"
    },
    {
        "id": "2",
        "title": "Stage 2: Native Element Extraction (docling-pdf)",
        "subtitle": "Extract text cells, bounding boxes, vector lines (shape_lines) & raster images",
        "badge": "LOW-LEVEL EXTRACTOR",
        "badge_color": ACCENT_CYAN,
        "detail_title": "Geometric Primitive Discovery",
        "details": [
            "• Text cells: Words and lines with exact bounding coordinates (bbox)",
            "• Shape lines: Axis-aligned vector strokes (tolerance 0.5 pt)",
            "• Raster images: Embedded JPEG/PNG/Flate streams with transforms",
            "• Metadata: PDF producer, page dimensions, rotation (/Rotate)",
        ],
        "step_num": 2,
        "active_box": "extract"
    },
    {
        "id": "3",
        "title": "Stage 3: Ruled Table Detection (Post-Processing)",
        "subtitle": "Union-Find grid connectivity, row/col edge clustering & word cell mapping",
        "badge": "RULED TABLE DETECTOR",
        "badge_color": ACCENT_AMBER,
        "detail_title": "Grid Clustering Algorithm (≥ 2×2 tables)",
        "details": [
            "• Union-Find: Joins vector lines touching within tolerance (1.5 pt)",
            "• Edge clustering: Discovers distinct Y (rows) and X (cols) grid lines",
            "• Acceptance: Requires >= 3 row edges and >= 3 column edges",
            "• Word assignment: Maps word centers to corresponding grid cells",
        ],
        "step_num": 3,
        "active_box": "tables"
    },
    {
        "id": "4",
        "title": "Stage 4: Reading-Order Block Grouping",
        "subtitle": "Spatial overlap heuristic, horizontal row alignment & multi-column sorting",
        "badge": "READING-ORDER ENGINE",
        "badge_color": ACCENT_PURPLE,
        "detail_title": "Spatial Text Block Aggregation",
        "details": [
            "• Lines sorted vertically; grouped if horizontal overlap & vertical gap in range",
            "• Vertical gap threshold: -0.5×h to +0.75×h of line height (h)",
            "• Row banding: Blocks with tops within 2 pt grouped into same row",
            "• Column sort: Left-to-right sorting produces correct multi-column flow",
        ],
        "step_num": 4,
        "active_box": "blocks"
    },
    {
        "id": "5",
        "title": "Stage 5: High-Fidelity Rendering & PNG Encoding",
        "subtitle": "Render PDF viewport to RGB buffer and encode dependency-free PNG",
        "badge": "RASTERIZER & EXPORTER",
        "badge_color": ACCENT_ROSE,
        "detail_title": "Visual Surface Generation",
        "details": [
            "• Viewport rasterization at configured DPI (e.g., 150/300 DPI)",
            "• Raw RGB pixel buffer output across multi-threaded workers",
            "• Dependency-free pure C++ / Rust Deflate PNG encoder",
            "• Encodes base64 inline PNG assets for zero-dependency HTML reports",
        ],
        "step_num": 5,
        "active_box": "render"
    },
    {
        "id": "6",
        "title": "Stage 6: Multi-Format Serialization & HTML Report",
        "subtitle": "Emit structured JSON (schema v1.0), CSV summaries & standalone SVG-overlay HTML",
        "badge": "OUTPUT MULTI-TARGET",
        "badge_color": ACCENT_GREEN,
        "detail_title": "Standardized Export Suite",
        "details": [
            "• Structured JSON: full hierarchy (pages, blocks, tables, shapes, images)",
            "• CSV Exports: tabular extractions (e.g. *_tables.csv)",
            "• HTML Report: standalone viewer with SVG overlay toggles & base64 PNG",
            "• Parity verification: Byte-level matching between C++20 and Rust demos",
        ],
        "step_num": 6,
        "active_box": "output"
    },
]

def draw_header(draw, stage):
    # Top banner
    draw.rectangle([0, 0, WIDTH, 75], fill=(15, 23, 42))
    draw.line([0, 75, WIDTH, 75], fill=PANEL_BORDER, width=1)
    
    # Title & Branding
    draw.text((25, 14), "docling-pdf-cpp", font=FONT_TITLE, fill=ACCENT_BLUE)
    draw.text((210, 18), "•  PDF Digestion & Extraction Pipeline", font=FONT_TITLE, fill=TEXT_WHITE)
    draw.text((25, 45), "Native C++20 / Rust PDF Parser with Ruled Table & Reading-Order Post-Processing", font=FONT_SUBTITLE, fill=TEXT_MUTED)

    # Progress pill / Step counter
    step_text = f"STEP {stage['step_num']} OF {len(STAGES)}"
    step_w = 110
    draw.rounded_rectangle([WIDTH - step_w - 25, 22, WIDTH - 25, 52], radius=15, fill=(30, 41, 59), outline=stage['badge_color'], width=1)
    draw.text((WIDTH - step_w - 10, 31), step_text, font=FONT_BADGE, fill=stage['badge_color'])

def draw_pipeline_bar(draw, current_idx):
    bar_y = 88
    bar_h = 42
    bar_w = WIDTH - 50
    step_w = bar_w / len(STAGES)
    
    pipeline_labels = [
        "1. Ingestion",
        "2. Extraction",
        "3. Ruled Tables",
        "4. Reading Order",
        "5. Rendering",
        "6. Serialization"
    ]
    
    for i, label in enumerate(pipeline_labels):
        x1 = 25 + int(i * step_w)
        x2 = 25 + int((i + 1) * step_w) - 6
        
        is_active = (i == current_idx)
        is_past = (i < current_idx)
        
        if is_active:
            fill_col = (30, 58, 138)  # Blue 900
            border_col = ACCENT_BLUE
            text_col = TEXT_WHITE
        elif is_past:
            fill_col = (19, 78, 74)   # Teal 900
            border_col = ACCENT_CYAN
            text_col = ACCENT_CYAN
        else:
            fill_col = PANEL_BG
            border_col = PANEL_BORDER
            text_col = TEXT_DIM
            
        draw.rounded_rectangle([x1, bar_y, x2, bar_y + bar_h], radius=6, fill=fill_col, outline=border_col, width=1 if not is_active else 2)
        
        # Draw status circle
        cx = x1 + 16
        cy = bar_y + bar_h // 2
        if is_past:
            draw.ellipse([cx - 6, cy - 6, cx + 6, cy + 6], fill=ACCENT_CYAN)
        elif is_active:
            draw.ellipse([cx - 6, cy - 6, cx + 6, cy + 6], fill=ACCENT_BLUE)
        else:
            draw.ellipse([cx - 5, cy - 5, cx + 5, cy + 5], outline=TEXT_DIM, width=1)
            
        draw.text((x1 + 30, bar_y + 13), label, font=FONT_BADGE, fill=text_col)

def draw_mock_document(draw, x0, y0, w, h, stage_idx, anim_progress):
    # Background document page (white sheet)
    draw.rounded_rectangle([x0, y0, x0 + w, y0 + h], radius=8, fill=(248, 250, 252), outline=(203, 213, 225), width=2)
    
    # Document header bar
    draw.rectangle([x0 + 15, y0 + 15, x0 + w - 15, y0 + 35], fill=(226, 232, 240))
    draw.text((x0 + 22, y0 + 19), "RESEARCH PAPER: DEEP PDF PARSING", font=FONT_LABEL, fill=(71, 85, 105))
    
    # Column layout coordinates
    col1_x = x0 + 18
    col1_w = (w - 46) // 2
    col2_x = col1_x + col1_w + 10
    col2_w = col1_w
    
    # Paragraph lines in col1
    y_p = y0 + 46
    for i in range(4):
        lw = col1_w - (20 if i == 3 else 0)
        draw.rectangle([col1_x, y_p, col1_x + lw, y_p + 7], fill=(148, 163, 184))
        y_p += 12
        
    # Table area in col1 (Ruled grid)
    tbl_y = y_p + 8
    tbl_w = col1_w
    tbl_h = 75
    
    # Table grid
    draw.rectangle([col1_x, tbl_y, col1_x + tbl_w, tbl_y + tbl_h], fill=(241, 245, 249), outline=(100, 116, 139), width=1)
    # Rows
    draw.line([col1_x, tbl_y + 20, col1_x + tbl_w, tbl_y + 20], fill=(100, 116, 139), width=1)
    draw.line([col1_x, tbl_y + 38, col1_x + tbl_w, tbl_y + 38], fill=(100, 116, 139), width=1)
    draw.line([col1_x, tbl_y + 56, col1_x + tbl_w, tbl_y + 56], fill=(100, 116, 139), width=1)
    # Cols
    draw.line([col1_x + tbl_w * 0.35, tbl_y, col1_x + tbl_w * 0.35, tbl_y + tbl_h], fill=(100, 116, 139), width=1)
    draw.line([col1_x + tbl_w * 0.70, tbl_y, col1_x + tbl_w * 0.70, tbl_y + tbl_h], fill=(100, 116, 139), width=1)
    
    # Table text cells
    draw.text((col1_x + 6, tbl_y + 5), "Metric", font=FONT_LABEL, fill=(30, 41, 59))
    draw.text((col1_x + tbl_w * 0.35 + 6, tbl_y + 5), "C++20", font=FONT_LABEL, fill=(30, 41, 59))
    draw.text((col1_x + tbl_w * 0.70 + 6, tbl_y + 5), "Rust", font=FONT_LABEL, fill=(30, 41, 59))
    
    draw.text((col1_x + 6, tbl_y + 24), "Speed", font=FONT_LABEL, fill=(71, 85, 105))
    draw.text((col1_x + tbl_w * 0.35 + 6, tbl_y + 24), "12 ms", font=FONT_LABEL, fill=(15, 118, 110))
    draw.text((col1_x + tbl_w * 0.70 + 6, tbl_y + 24), "12 ms", font=FONT_LABEL, fill=(15, 118, 110))

    draw.text((col1_x + 6, tbl_y + 42), "Parity", font=FONT_LABEL, fill=(71, 85, 105))
    draw.text((col1_x + tbl_w * 0.35 + 6, tbl_y + 42), "100%", font=FONT_LABEL, fill=(15, 118, 110))
    draw.text((col1_x + tbl_w * 0.70 + 6, tbl_y + 42), "100%", font=FONT_LABEL, fill=(15, 118, 110))
    
    # Image figure in col2
    fig_y = y0 + 46
    fig_h = 85
    draw.rectangle([col2_x, fig_y, col2_x + col2_w, fig_y + fig_h], fill=(226, 232, 240), outline=(148, 163, 184), width=1)
    # Draw image mountain icon / chart
    draw.polygon([
        (col2_x + 10, fig_y + fig_h - 10),
        (col2_x + col2_w * 0.4, fig_y + 25),
        (col2_x + col2_w * 0.7, fig_y + fig_h - 10)
    ], fill=(148, 163, 184))
    draw.polygon([
        (col2_x + col2_w * 0.5, fig_y + fig_h - 10),
        (col2_x + col2_w * 0.8, fig_y + 35),
        (col2_x + col2_w - 10, fig_y + fig_h - 10)
    ], fill=(203, 213, 225))
    draw.ellipse([col2_x + col2_w * 0.25, fig_y + 15, col2_x + col2_w * 0.25 + 16, fig_y + 31], fill=(251, 191, 36))
    draw.text((col2_x + 12, fig_y + fig_h - 22), "Figure 1: PDF Extracted Image", font=FONT_LABEL, fill=(51, 65, 85))
    
    # Text lines in col2 below figure
    y_p2 = fig_y + fig_h + 12
    for i in range(7):
        lw = col2_w - (30 if i in (2, 6) else 0)
        draw.rectangle([col2_x, y_p2, col2_x + lw, y_p2 + 7], fill=(148, 163, 184))
        y_p2 += 12

    # Text lines in col1 below table
    y_p3 = tbl_y + tbl_h + 10
    for i in range(4):
        lw = col1_w - (25 if i == 3 else 0)
        draw.rectangle([col1_x, y_p3, col1_x + lw, y_p3 + 7], fill=(148, 163, 184))
        y_p3 += 12

    # OVERLAYS ACCORDING TO STAGES
    if stage_idx == 0:
        # Ingestion: Scanner Beam Animation
        scan_y = int(y0 + 20 + (h - 40) * anim_progress)
        draw.line([x0 + 10, scan_y, x0 + w - 10, scan_y], fill=ACCENT_BLUE, width=3)
        # Glow area
        draw.rectangle([x0 + 10, max(y0+10, scan_y - 12), x0 + w - 10, min(y0+h-10, scan_y + 12)], fill=(56, 189, 248, 40))
        draw.text((x0 + 20, scan_y - 18), "PARSING STREAMS & XREF...", font=FONT_LABEL, fill=(2, 132, 199))

    elif stage_idx == 1:
        # Stage 2: Geometric bbox extraction (Cyan bounding boxes)
        # Text line bounding boxes
        y_p = y0 + 46
        for i in range(4):
            lw = col1_w - (20 if i == 3 else 0)
            draw.rectangle([col1_x - 2, y_p - 2, col1_x + lw + 2, y_p + 9], outline=ACCENT_CYAN, width=1)
            y_p += 12
        # Image box
        draw.rectangle([col2_x - 2, fig_y - 2, col2_x + col2_w + 2, fig_y + fig_h + 2], outline=(236, 72, 153), width=2)
        draw.text((col2_x + 4, fig_y + 4), "IMAGE_CELL", font=FONT_LABEL, fill=(219, 39, 119))
        # Vector shape lines (highlighted)
        draw.rectangle([col1_x - 2, tbl_y - 2, col1_x + tbl_w + 2, tbl_y + tbl_h + 2], outline=ACCENT_AMBER, width=1)
        draw.text((col1_x + 4, tbl_y - 12), "SHAPE_LINES (0.5pt)", font=FONT_LABEL, fill=(180, 83, 9))

    elif stage_idx == 2:
        # Stage 3: Ruled Table detection (Amber table bounding box & grid cells)
        draw.rounded_rectangle([col1_x - 4, tbl_y - 4, col1_x + tbl_w + 4, tbl_y + tbl_h + 4], radius=4, outline=ACCENT_AMBER, width=2)
        # Pulsing badge for table
        draw.rectangle([col1_x + tbl_w - 95, tbl_y - 12, col1_x + tbl_w + 2, tbl_y + 3], fill=ACCENT_AMBER)
        draw.text((col1_x + tbl_w - 92, tbl_y - 10), "TABLE (3x3 grid)", font=FONT_LABEL, fill=(0, 0, 0))
        # Individual grid cell highlights
        draw.rectangle([col1_x + 2, tbl_y + 2, col1_x + tbl_w * 0.35 - 2, tbl_y + 18], fill=(254, 243, 199))
        draw.rectangle([col1_x + tbl_w * 0.35 + 2, tbl_y + 22, col1_x + tbl_w * 0.70 - 2, tbl_y + 36], fill=(254, 243, 199))

    elif stage_idx == 3:
        # Stage 4: Reading-order blocks (Purple block groupings with ordered arrows)
        # Block 1 (Header)
        draw.rounded_rectangle([x0 + 12, y0 + 12, x0 + w - 12, y0 + 38], radius=3, outline=ACCENT_PURPLE, width=2)
        draw.ellipse([x0 + w - 24, y0 + 16, x0 + w - 10, y0 + 30], fill=ACCENT_PURPLE)
        draw.text((x0 + w - 20, y0 + 18), "1", font=FONT_LABEL, fill=(255, 255, 255))
        
        # Block 2 (Col 1 top paragraph)
        draw.rounded_rectangle([col1_x - 4, y0 + 42, col1_x + col1_w + 4, y0 + 94], radius=3, outline=ACCENT_PURPLE, width=2)
        draw.ellipse([col1_x + col1_w - 12, y0 + 44, col1_x + col1_w + 2, y0 + 58], fill=ACCENT_PURPLE)
        draw.text((col1_x + col1_w - 8, y0 + 46), "2", font=FONT_LABEL, fill=(255, 255, 255))

        # Block 3 (Col 1 table block)
        draw.rounded_rectangle([col1_x - 4, tbl_y - 4, col1_x + tbl_w + 4, tbl_y + tbl_h + 4], radius=3, outline=ACCENT_AMBER, width=2)
        draw.ellipse([col1_x + tbl_w - 12, tbl_y - 2, col1_x + tbl_w + 2, tbl_y + 12], fill=ACCENT_AMBER)
        draw.text((col1_x + tbl_w - 8, tbl_y), "3", font=FONT_LABEL, fill=(0, 0, 0))

        # Block 4 (Col 2 image block)
        draw.rounded_rectangle([col2_x - 4, fig_y - 4, col2_x + col2_w + 4, fig_y + fig_h + 4], radius=3, outline=(219, 39, 119), width=2)
        draw.ellipse([col2_x + col2_w - 12, fig_y - 2, col2_x + col2_w + 2, fig_y + 12], fill=(219, 39, 119))
        draw.text((col2_x + col2_w - 8, fig_y), "4", font=FONT_LABEL, fill=(255, 255, 255))

        # Block 5 (Col 2 text)
        draw.rounded_rectangle([col2_x - 4, y_p2 - 84, col2_x + col2_w + 4, y_p2 + 4], radius=3, outline=ACCENT_PURPLE, width=2)
        draw.ellipse([col2_x + col2_w - 12, y_p2 - 82, col2_x + col2_w + 2, y_p2 - 68], fill=ACCENT_PURPLE)
        draw.text((col2_x + col2_w - 8, y_p2 - 80), "5", font=FONT_LABEL, fill=(255, 255, 255))

    elif stage_idx == 4:
        # Stage 5: Raster rendering
        draw.rounded_rectangle([x0 + 4, y0 + 4, x0 + w - 4, y0 + h - 4], radius=6, outline=ACCENT_ROSE, width=2)
        draw.rectangle([x0 + w - 110, y0 + h - 25, x0 + w - 10, y0 + h - 8], fill=ACCENT_ROSE)
        draw.text((x0 + w - 102, y0 + h - 23), "RGB PNG (300 DPI)", font=FONT_LABEL, fill=(255, 255, 255))

    elif stage_idx == 5:
        # Stage 6: HTML / Multi-target view
        draw.rounded_rectangle([x0 + 2, y0 + 2, x0 + w - 2, y0 + h - 2], radius=6, outline=ACCENT_GREEN, width=2)
        draw.rectangle([x0 + 10, y0 + h - 26, x0 + 180, y0 + h - 8], fill=ACCENT_GREEN)
        draw.text((x0 + 16, y0 + h - 24), "REPORT + SVG OVERLAY ACTIVE", font=FONT_LABEL, fill=(15, 23, 42))

def draw_stage_card(draw, stage, anim_progress):
    # Left Panel: Interactive Visual Representation
    card_x = 25
    card_y = 145
    card_w = 480
    card_h = 475
    
    draw.rounded_rectangle([card_x, card_y, card_x + card_w, card_y + card_h], radius=10, fill=PANEL_BG, outline=PANEL_BORDER, width=1)
    
    # Header inside visual panel
    draw.rectangle([card_x, card_y, card_x + card_w, card_y + 40], fill=(24, 33, 47))
    draw.text((card_x + 15, card_y + 12), "STAGE VISUALIZATION", font=FONT_BADGE, fill=TEXT_MUTED)
    draw.text((card_x + card_w - 170, card_y + 12), stage['badge'], font=FONT_BADGE, fill=stage['badge_color'])
    
    # Document canvas inside panel
    doc_x = card_x + 20
    doc_y = card_y + 55
    doc_w = card_w - 40
    doc_h = card_h - 75
    
    draw_mock_document(draw, doc_x, doc_y, doc_w, doc_h, stage['step_num'] - 1, anim_progress)
    
    # Right Panel: Structured Details & Technical Flow
    r_x = card_x + card_w + 20
    r_y = card_y
    r_w = WIDTH - r_x - 25
    r_h = card_h
    
    draw.rounded_rectangle([r_x, r_y, r_x + r_w, r_y + r_h], radius=10, fill=PANEL_BG, outline=PANEL_BORDER, width=1)
    
    # Title section
    draw.text((r_x + 25, r_y + 20), stage['title'], font=FONT_STEP_TITLE, fill=TEXT_WHITE)
    draw.text((r_x + 25, r_y + 48), stage['subtitle'], font=FONT_STEP_DESC, fill=TEXT_MUTED)
    
    draw.line([r_x + 25, r_y + 75, r_x + r_w - 25, r_y + 75], fill=PANEL_BORDER, width=1)
    
    # Stage Details Box
    draw.text((r_x + 25, r_y + 90), stage['detail_title'], font=FONT_CODE_BOLD, fill=stage['badge_color'])
    
    y_dt = r_y + 118
    for item in stage['details']:
        draw.text((r_x + 25, y_dt), item, font=FONT_STEP_DESC, fill=TEXT_WHITE)
        y_dt += 26
        
    draw.line([r_x + 25, r_y + 230, r_x + r_w - 25, r_y + 230], fill=PANEL_BORDER, width=1)
    
    # Code / Data Structure Snapshot Box
    draw.text((r_x + 25, r_y + 242), "Pipeline Component Architecture & Artifacts:", font=FONT_CODE_BOLD, fill=ACCENT_CYAN)
    
    code_box_x = r_x + 25
    code_box_y = r_y + 268
    code_box_w = r_w - 50
    code_box_h = 185
    draw.rounded_rectangle([code_box_x, code_box_y, code_box_x + code_box_w, code_box_y + code_box_h], radius=6, fill=(15, 23, 42), outline=PANEL_BORDER, width=1)
    
    # Code lines matching current stage
    code_snippets = {
        1: [
            ("// C++20 / Rust Ingestion Engine", ACCENT_BLUE),
            ("auto doc = dpdf::open_pdf(path);", TEXT_WHITE),
            ("assert(doc.magic_header() == \"%PDF-\");", TEXT_MUTED),
            ("size_t page_count = doc.page_count();", TEXT_WHITE),
            ("ParallelWorkerPool pool(std::thread::hardware_concurrency());", TEXT_MUTED),
            ("auto pages = pool.map(doc.pages(), &extract_page);", ACCENT_CYAN)
        ],
        2: [
            ("// docling-pdf Native Geometry Extraction", ACCENT_BLUE),
            ("dpdf::PageData page = doc.extract_page(page_idx);", TEXT_WHITE),
            ("std::vector<Cell> words = page.words(); // bbox, font, text", TEXT_MUTED),
            ("std::vector<Line> lines = page.lines(); // line cell boxes", TEXT_MUTED),
            ("std::vector<Segment> shapes = page.shape_lines(0.5/*tol*/);", ACCENT_AMBER),
            ("std::vector<ImageItem> images = page.images(); // raster streams", ACCENT_ROSE)
        ],
        3: [
            ("// Ruled Table Detection Algorithm", ACCENT_AMBER),
            ("UnionFind uf = cluster_connected_segments(shapes, 1.5/*tol*/);", TEXT_WHITE),
            ("auto grids = uf.find_distinct_grids();", TEXT_MUTED),
            ("for (auto& grid : grids) {", TEXT_WHITE),
            ("  if (grid.row_edges() >= 3 && grid.col_edges() >= 3) {", ACCENT_GREEN),
            ("    assign_words_to_grid_cells(grid, words); // 2x2+ table", TEXT_MUTED),
            ("  }", TEXT_WHITE),
            ("}", TEXT_WHITE)
        ],
        4: [
            ("// Reading-Order Block Grouping", ACCENT_PURPLE),
            ("std::vector<Line> sorted_lines = sort_by_top(lines);", TEXT_WHITE),
            ("auto blocks = group_overlapping_lines(sorted_lines, -0.5, 0.75);", ACCENT_PURPLE),
            ("auto rows = cluster_blocks_by_top(blocks, 2.0/*pt tolerance*/);", TEXT_MUTED),
            ("for (auto& row : rows) row.sort_left_to_right();", TEXT_WHITE),
            ("return flatten_reading_order(rows); // multi-column resolved", ACCENT_CYAN)
        ],
        5: [
            ("// Native Viewport Rasterizer & PNG Encoder", ACCENT_ROSE),
            ("dpdf::Bitmap rgb_buffer = doc.render_page(page_idx, 150/*DPI*/);", TEXT_WHITE),
            ("std::vector<uint8_t> png_bytes = dpdf::encode_png(rgb_buffer);", ACCENT_ROSE),
            ("std::string base64_png = dpdf::to_base64(png_bytes);", TEXT_MUTED),
            ("// Embed directly into standalone HTML report", TEXT_MUTED)
        ],
        6: [
            ("// Unified JSON / CSV / HTML Serialization", ACCENT_GREEN),
            ("dpdf::export_json(\"output/report.json\", doc_model);", TEXT_WHITE),
            ("dpdf::export_csv(\"output/report_tables.csv\", doc_model.tables);", TEXT_MUTED),
            ("dpdf::export_html_report(\"output/report.html\", doc_model, base64_png);", ACCENT_CYAN),
            ("parity::verify_cpp_rust_parity(json_cpp, json_rust); // 100% byte match", ACCENT_GREEN)
        ]
    }
    
    snippet = code_snippets.get(stage['step_num'], [])
    c_y = code_box_y + 12
    for line, color in snippet:
        draw.text((code_box_x + 15, c_y), line, font=FONT_CODE, fill=color)
        c_y += 22

def generate_frame(stage_idx, subframe, total_subframes=4):
    img = Image.new("RGB", (WIDTH, HEIGHT), BG_COLOR)
    draw = ImageDraw.Draw(img)
    
    stage = STAGES[stage_idx]
    anim_progress = (subframe + 0.5) / total_subframes
    
    draw_header(draw, stage)
    draw_pipeline_bar(draw, stage_idx)
    draw_stage_card(draw, stage, anim_progress)
    
    return img

def main():
    output_dir = "/Users/alainairom/Devs/docling-pdf-cpp/Docs"
    os.makedirs(output_dir, exist_ok=True)
    gif_path = os.path.join(output_dir, "docling-pdf-pipeline.gif")
    
    frames = []
    durations = []
    
    # For each stage, generate subframes for smooth transitions
    for stage_idx in range(len(STAGES)):
        subframes_count = 6
        for sf in range(subframes_count):
            frame = generate_frame(stage_idx, sf, subframes_count)
            frames.append(frame)
            # Hold longer on the middle/final subframe of each stage
            if sf == subframes_count - 1:
                durations.append(1800)  # 1.8s pause on completed stage
            else:
                durations.append(250)   # 250ms for transition frames
                
    print(f"Saving animated GIF with {len(frames)} frames to {gif_path}...")
    frames[0].save(
        gif_path,
        save_all=True,
        append_images=frames[1:],
        duration=durations,
        loop=0,
        optimize=True
    )
    print(f"GIF successfully created: {gif_path} ({os.path.getsize(gif_path)} bytes)")

if __name__ == "__main__":
    main()
