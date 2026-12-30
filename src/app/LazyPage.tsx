import { Component, Suspense, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

function PageStatus({ failed = false }: { failed?: boolean }) {
  const { t } = useTranslation();
  return <div className="page route-status">
    <p role={failed ? "alert" : "status"}>{t(failed ? "app.pageUnavailable" : "app.pageLoading")}</p>
  </div>;
}

class PageBoundary extends Component<{ children: ReactNode; quiet?: boolean }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() { return { failed: true }; }
  render() {
    return this.state.failed ? (this.props.quiet ? null : <PageStatus failed />) : this.props.children;
  }
}

/** Only the deferred page suspends. The home, persistent preparation, navigation
 * and dialogs remain outside. The fallback never steals keyboard/controller focus. */
export function LazyPage({ children, quiet }: { children: ReactNode; quiet?: boolean }) {
  return <PageBoundary quiet={quiet}>
    <Suspense fallback={quiet ? null : <PageStatus />}>{children}</Suspense>
  </PageBoundary>;
}
