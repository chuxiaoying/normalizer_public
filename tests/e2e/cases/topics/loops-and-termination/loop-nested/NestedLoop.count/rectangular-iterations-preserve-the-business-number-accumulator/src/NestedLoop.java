class NestedLoop { static double count() { double sum = 0.0; int rows = 2; int columns = 3; for (int row=0; row<rows; row++) { for(int col=0; col<columns; col++) sum = sum + 0.5; } return sum; } }
