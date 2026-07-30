PROJECT := gba_music_demo
TARGET  := $(PROJECT).gba

PREFIX  := arm-none-eabi-
CC      := $(PREFIX)gcc
OBJCOPY := $(PREFIX)objcopy

ARCH    := -mthumb -mthumb-interwork -mcpu=arm7tdmi

CFLAGS  := $(ARCH) -O2 -Wall -ffast-math -ffunction-sections -fdata-sections
CFLAGS  += -Iinclude -Isrc

LDFLAGS := $(ARCH) -Wl,-Map,$(PROJECT).map -nostartfiles -Wl,--gc-sections

LIBS    := -lgcc

LIB_SRC := src/gba_music.c
LIB_OBJ := build/gba_music.o

EXAMPLE_SRC := examples/basic/main.c
EXAMPLE_OBJ := build/example_main.o

all: $(TARGET)

build:
	mkdir -p build

$(LIB_OBJ): $(LIB_SRC) | build
	$(CC) $(CFLAGS) -c $< -o $@

$(EXAMPLE_OBJ): $(EXAMPLE_SRC) | build
	$(CC) $(CFLAGS) -c $< -o $@

$(TARGET): $(LIB_OBJ) $(EXAMPLE_OBJ)
	$(CC) $(LDFLAGS) $^ -o build/$(PROJECT).elf $(LIBS)
	$(OBJCOPY) -O binary build/$(PROJECT).elf $@

clean:
	rm -rf build $(TARGET) *.gba *.elf *.map

.PHONY: all clean
