class SmallLoop { static int total(int n, int stop) { int sum=0; for (int i = 0; i < n; i = i == 2147483646 ? -2147483648 : i + 2) { if (i == stop) break; sum += i; } return sum; }  }
