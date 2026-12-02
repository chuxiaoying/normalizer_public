class SmallLoop { static int total() { int sum=0; for (int i=0; i<4; i++) { if (i == 3) break; sum = amount(i) + sum; } return sum; } static int amount(int item) { return item + 2; } }
