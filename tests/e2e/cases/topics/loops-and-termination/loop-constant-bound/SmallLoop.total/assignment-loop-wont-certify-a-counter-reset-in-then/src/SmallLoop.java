class SmallLoop { static int total() { int i = -1; int s = 0; for (i = 0; i < 5; i++) { if (i > 0) { i = i - i; } s += i; } return s; }  }
