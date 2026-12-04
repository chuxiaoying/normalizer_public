class SmallLoop {
    static int total() {
        int stock = 13;
        for (int batch = 0; batch < 2; batch++) {
            switch (batch) {
                case 0:
                    for (int quantity : new int[] {2, 5}) {
                        stock -= quantity;
                        break;
                    }
                    stock -= 1;
                    break;
                default:
                    stock -= 3;
            }
        }
        return stock;
    }
}
