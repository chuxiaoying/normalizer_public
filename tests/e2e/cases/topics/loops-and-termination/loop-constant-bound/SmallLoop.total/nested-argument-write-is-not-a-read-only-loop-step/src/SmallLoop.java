class SmallLoop { static int total() { int sum = 0; for (int i = 0; i < 8; i++) { sum += twice(i = 0) + 1; } return sum; } static int twice(int value) { return value + value; } }
