class SmallLoop { static int total() { int i = 0; int count = 5; while (before(i)) { count += 3; i++; } return count; } static boolean before(int x) { return x < 2; } }
