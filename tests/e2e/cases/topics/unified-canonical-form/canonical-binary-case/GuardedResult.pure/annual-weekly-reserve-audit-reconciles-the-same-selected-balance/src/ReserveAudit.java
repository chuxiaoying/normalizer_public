class ReserveAudit {
    static int difference(boolean applyWeeklyRelease, int opening) {
        int projected = opening;
        for (int week = 0; week < 52; week++) {
            projected = projected / 2;
        }

        int booked = opening;
        for (int weeksLeft = 52; weeksLeft > 0; weeksLeft--) {
            booked = booked / 2;
        }

        int estimate = applyWeeklyRelease ? projected : opening;
        int ledger = applyWeeklyRelease ? booked : opening;
        return estimate - ledger;
    }
}
