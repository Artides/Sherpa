// sherpa: generated lend.loan-store/conformanceTests from lend.loan-store@0.1.0 key eaee87d46989 by android@1.0.0. Do not edit.
package lend.loanstore.conformance

import kotlinx.coroutines.test.runTest
import lend.loanstore.LendLoanStoreContract
import lend.loanstore.makeLendLoanStore
import org.junit.Test
import sherpa.runtime.SherpaEnvironment

/**
 * Runs the contract kit of lend.loan-store against the module people wrote, native/android/loanstore:
 * the port its factory `makeLendLoanStore` makes, in the port's package. Each call prints one
 * `SHERPA-CONTRACT` line, compared by the engine.
 */
class ConformanceTests {
    @Test
    fun test_contract() =
        runTest {
            LendLoanStoreContract.run { makeLendLoanStore(SherpaEnvironment(testing = true)) }
        }
}
