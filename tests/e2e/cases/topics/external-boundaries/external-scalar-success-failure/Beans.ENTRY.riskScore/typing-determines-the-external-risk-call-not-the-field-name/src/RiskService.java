import normalizer.intrinsics.N;

class RiskService {
    @N.External
    private final RiskClient sql;

    RiskService(RiskClient sql) {
        this.sql = sql;
    }

    int riskScore(int accountId) {
        try {
            return sql.fetchScore(accountId);
        } catch (RiskUnavailable ignored) {
            return 0;
        }
    }
}

class RiskClient {
    native int fetchScore(int accountId) throws RiskUnavailable;
}

class RiskUnavailable extends RuntimeException {}

class Beans {
    static final RiskService ENTRY = new RiskService(new RiskClient());
}
