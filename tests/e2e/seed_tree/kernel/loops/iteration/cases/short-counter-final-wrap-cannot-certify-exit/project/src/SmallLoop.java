class SmallLoop { static int total() { short i = 0; for (i = 32767; i <= 32767; i = (short) (i == 32767 ? -32768 : i + 1)) {} return i; }  }
