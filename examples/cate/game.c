// BOX: a box you move with the D-pad, written in Cate, inufuto's C-like language. Cate85
// compiles it for the SM85 family; Asm85 and LinkBE (asm8) assemble and link it to
// game.bin, a flat binary at 5000 with its variables at E000. cate.s puts the cart header
// in front of it and gives it the four routines below: see README.md.
//
// Cate passes byte arguments in r1, r3, r5, r7 and returns a byte in r1. A function keeps
// every other register it uses, so the routines in cate.s do too.

extern void ClearScreen();                          // both VRAM pages to pen 0
extern void PutByte(byte x, byte row, byte value);  // 4 pixels of column x, rows 4 x row on
extern byte ReadPad();                              // held: U D L R Menu Pause Sound A
extern void WaitFrame();                            // until the next tick, 60 a second

constexpr byte Up = 1;
constexpr byte Down = 2;
constexpr byte Left = 4;
constexpr byte Right = 8;

constexpr byte Width = 200;     // pixels
constexpr byte Rows = 40;       // VRAM bytes in a column: 160 pixels, 4 to a byte
constexpr byte BoxW = 8;        // pixels
constexpr byte BoxRows = 2;     // 8 pixels
constexpr byte Black = 255;     // pen 3 in all four pixels of a byte

// RAM isn't cleared before the game starts: Main sets every variable it reads.
byte boxX;
byte boxRow;
byte moves;                     // how often the box has moved, for the test

void Fill(byte x, byte row, byte w, byte rows, byte value)
{
    while (rows != 0) {
        byte i;
        byte n;
        i = x;
        n = w;
        while (n != 0) {
            PutByte(i, row, value);
            ++i;
            --n;
        }
        ++row;
        --rows;
    }
}

void DrawFrame()
{
    byte x;
    x = 0;
    while (x != Width) {
        PutByte(x, 0, 192);         // the top pixel of the top byte (bits 7-6)
        PutByte(x, Rows - 1, 3);    // the bottom pixel of the bottom byte (bits 1-0)
        ++x;
    }
    Fill(0, 0, 1, Rows, Black);
    Fill(Width - 1, 0, 1, Rows, Black);
}

void DrawBox(byte value)
{
    Fill(boxX, boxRow, BoxW, BoxRows, value);
}

void Main()
{
    ClearScreen();
    DrawFrame();
    boxX = (Width - BoxW) / 2;
    boxRow = (Rows - BoxRows) / 2;
    moves = 0;
    DrawBox(Black);
    while (true) {
        WaitFrame();
        byte pad;
        byte x;
        byte row;
        pad = ReadPad();
        x = boxX;
        row = boxRow;
        if ((pad & Left) != 0 && x > 1) {
            --x;
        }
        if ((pad & Right) != 0 && x < Width - 1 - BoxW) {
            ++x;
        }
        if ((pad & Up) != 0 && row > 1) {
            --row;
        }
        if ((pad & Down) != 0 && row < Rows - 1 - BoxRows) {
            ++row;
        }
        if (x != boxX || row != boxRow) {
            DrawBox(0);
            boxX = x;
            boxRow = row;
            DrawBox(Black);
            ++moves;
        }
    }
}
