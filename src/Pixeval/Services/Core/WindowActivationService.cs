using System.Threading.Tasks;

namespace Pixeval.Services.Core;

/// <summary>External update checks and release announcements for a newly opened window.</summary>
public interface IWindowActivationService
{
    Task ActivateAsync(ViewContainerBase container);
}

internal sealed class WindowActivationService : IWindowActivationService
{
    public Task ActivateAsync(ViewContainerBase container) =>
        container.GetRequiredUiService<IAppUpdateNotificationCoordinator>().CheckAndNotifyUpdatesAsync();
}
