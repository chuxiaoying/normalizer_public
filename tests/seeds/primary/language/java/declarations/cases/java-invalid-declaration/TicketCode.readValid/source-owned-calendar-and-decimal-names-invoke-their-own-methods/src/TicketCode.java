final class BigDecimal {
    final int units;
    BigDecimal(int units) { this.units = units; }
    int total() { return units + 2; }
}

final class LocalDate {
    final int cycles;
    LocalDate(int cycles) { this.cycles = cycles; }
    int elapsed() { return cycles + 3; }
}

class TicketCode {
    static int readValid(int units, int cycles) {
        BigDecimal quantity = new BigDecimal(units);
        LocalDate date = new LocalDate(cycles);
        return quantity.total() + date.elapsed();
    }
}
