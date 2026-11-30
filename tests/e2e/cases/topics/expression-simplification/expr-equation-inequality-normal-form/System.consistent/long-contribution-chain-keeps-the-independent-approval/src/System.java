class System {
    static boolean consistent(int opening, int multiplier, int contribution, int limit, boolean accepted) {
        int projected = opening;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        projected = projected * multiplier + contribution;
        if (projected + 2 == limit + 1) {
            return accepted && projected + 2 == limit + 1;
        }
        return accepted;
    }
}
