import normalizer.intrinsics.N;

class Stock {
    int units = 3;
}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();
    @N.EntryState int attempts;

    int read() {
        Stock stock = new Stock();
        int total = 0;
        try {
            while (stock.units > 0) {
                stock.units -= 1;
                total += 2;
            }
            return total;
        } finally {
            attempts = 9;
        }
    }
}
