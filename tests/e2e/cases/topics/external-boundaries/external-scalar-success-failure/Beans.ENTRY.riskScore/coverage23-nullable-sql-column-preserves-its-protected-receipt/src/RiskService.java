import normalizer.intrinsics.N;

class Timeout extends RuntimeException {}
class BillFilter { int id; @N.Nullable String memo; }
class RiskClient {
    native String fetchMemo(int accountId) throws Timeout;
}
class RiskService {
    @N.External private final RiskClient riskClient;
    RiskService(RiskClient riskClient) { this.riskClient = riskClient; }

    int riskScore(int accountId, boolean enabled) {
        if (!enabled) return 31;
        String target = riskClient.fetchMemo(accountId);
        BillFilter[] rows;
        /* @normalizer-ir rows = from bill as b
           where b.id > 0 and b.memo == target
           yield { id: b.id, memo: b.memo } */
        int matches;
        /* @normalizer-ir matches = count from rows as r */
        return matches;
    }
}
class Beans { static final RiskService ENTRY = new RiskService(new RiskClient()); }
